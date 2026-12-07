import asyncio
import logging
import os
import signal
import threading

from BlocksProcessor import BlocksProcessor
from TxAddrMappingUpdater import TxAddrMappingUpdater
from VirtualChainProcessor import VirtualChainProcessor
from dbsession import require_schema
from helper import KeyValueStore
from kaspad.KaspadMultiClient import KaspadMultiClient

logging.basicConfig(format="%(asctime)s::%(levelname)s::%(name)s::%(message)s",
                    level=logging.DEBUG if os.getenv("DEBUG", False) else logging.INFO,
                    handlers=[
                        logging.StreamHandler()
                    ]
                    )

# disable sqlalchemy notifications
logging.getLogger('sqlalchemy').setLevel(logging.ERROR)

# get file logger
_logger = logging.getLogger(__name__)

# the schema comes from the API migrations; do not create a divergent one here
_logger.info(f'Database schema version {require_schema()}.')

kaspad_hosts = []

for i in range(100):
    try:
        kaspad_hosts.append(os.environ[f"KASPAD_HOST_{i + 1}"].strip())
    except KeyError:
        break

if not kaspad_hosts:
    raise Exception('Please set at least KASPAD_HOST_1 environment variable.')

# create Kaspad client
client = KaspadMultiClient(kaspad_hosts)
task_runner = None
shutdown_event = threading.Event()


def chain_identity():
    # the network and the newest block the index is built on (the cursor, else where history starts)
    network = KeyValueStore.get("network_name")
    anchor = KeyValueStore.get("vspc_last_start_hash") or KeyValueStore.get("history_start_hash")
    return (network, anchor) if network and anchor else None


client.identity = chain_identity


async def main():
    # initialize kaspads; a node on another chain than the index is never used (KaspadMultiClient)
    await client.initialize_all()

    # wait for client to be synced
    while client.kaspads[0].is_synced == False:
        _logger.info('Client not synced yet. Waiting...')
        await asyncio.sleep(60)

    # optional trusted genesis: refuse to index (even the first time) from a node that does not have it
    expected_genesis = os.getenv("EXPECTED_GENESIS_HASH", "").strip().lower()
    if expected_genesis:
        genesis = (await client.request("getBlockRequest", {"hash": expected_genesis, "includeTransactions": False}))
        genesis = genesis["getBlockResponse"]
        if genesis.get("error") or genesis.get("block", {}).get("header", {}).get("parents"):
            raise SystemExit(f"kaspad is not on the expected chain: genesis {expected_genesis} not found")
        _logger.info(f"Node has the expected genesis {expected_genesis}.")

    # find last acceptedTx's block hash, when restarting this tool
    start_hash = KeyValueStore.get("vspc_last_start_hash")

    # empty database: backfill from the earliest block the node retains and record where history starts, once (a
    # restart before the first cursor commit must not move it forward). Starting at the tip would silently drop all
    # earlier history.
    if not start_hash:
        start_hash = KeyValueStore.get("history_start_hash")
    if not start_hash:
        daginfo = await client.request("getBlockDagInfoRequest", {})
        start_hash = daginfo["getBlockDagInfoResponse"]["pruningPointHash"]
        start_block = await client.request("getBlockRequest", {"hash": start_hash, "includeTransactions": False})
        from_genesis = not start_block["getBlockResponse"]["block"]["header"].get("parents")
        KeyValueStore.set("history_from_genesis", "true" if from_genesis else "false")
        KeyValueStore.set("history_start_hash", start_hash)

    if not KeyValueStore.get("network_name"):  # first start, or a database from before the identity check
        daginfo = await client.request("getBlockDagInfoRequest", {})
        KeyValueStore.set("network_name", daginfo["getBlockDagInfoResponse"]["networkName"])

    _logger.info(f"Start hash: {start_hash}, network: {KeyValueStore.get('network_name')}")

    # create instances of blocksprocessor and virtualchainprocessor
    bp = BlocksProcessor(client)
    vcp = VirtualChainProcessor(client, start_hash)

    async def handle_blocks_commited(e):
        """
        this function is executed, when a new cluster of blocks were added to the database
        """
        global task_runner
        if task_runner and not task_runner.done():
            return

        _logger.debug('Update is_accepted for TXs.')

        async def run_with_error_handling():
            try:
                await vcp.yield_to_database()
            except Exception as ex:
                _logger.exception(f'Error in yield_to_database: {ex}')

        task_runner = asyncio.create_task(run_with_error_handling())

    # set up event to fire after adding new blocks
    bp.on_commited += handle_blocks_commited

    # SIGTERM/SIGINT: stop polling, store the queued partial cluster and apply acceptance once more, then exit.
    # (signal.signal handlers alone only set the thread's event; the asyncio loop never stopped.)
    main_task = asyncio.current_task()
    loop = asyncio.get_running_loop()

    def request_shutdown(sig):
        _logger.info(f'Received {sig.name}, shutting down after storing queued blocks.')
        shutdown_event.set()
        main_task.cancel()

    for sig in (signal.SIGTERM, signal.SIGINT):
        loop.add_signal_handler(sig, request_shutdown, sig)

    # start blocks processor working concurrent
    try:
        await bp.loop(start_hash)
    except asyncio.CancelledError:
        if bp.blocks_to_add:
            await bp.commit_all()
        if task_runner and not task_runner.done():
            await task_runner
        await vcp.yield_to_database()
        _logger.info('Shutdown complete.')
    except Exception:
        _logger.exception('Exception occured and script crashed..')
        raise


if __name__ == '__main__':
    def signal_handler(signum, frame):
        _logger.info(f'Received signal {signum}, initiating graceful shutdown...')
        shutdown_event.set()

    # Register signal handlers for graceful shutdown
    signal.signal(signal.SIGTERM, signal_handler)
    signal.signal(signal.SIGINT, signal_handler)

    tx_addr_mapping_updater = TxAddrMappingUpdater()
    tx_addr_mapping_updater.shutdown_event = shutdown_event


    # custom exception hook for thread
    def custom_hook(args):
        global tx_addr_mapping_updater
        # report the failure
        _logger.error(f'Thread failed: {args.exc_value}')
        thread = args[3]

        # check if TxAddrMappingUpdater
        if thread.name == 'TxAddrMappingUpdater' and not shutdown_event.is_set():
            p = threading.Thread(target=tx_addr_mapping_updater.loop, daemon=True, name="TxAddrMappingUpdater")
            p.start()
            raise Exception("TxAddrMappingUpdater thread crashed.")


    # set the exception hook
    threading.excepthook = custom_hook

    # run TxAddrMappingUpdater
    # will be rerun
    _logger.info('Starting updater thread now.')
    threading.Thread(target=tx_addr_mapping_updater.loop, daemon=True, name="TxAddrMappingUpdater").start()
    _logger.info('Starting main thread now.')

    try:
        asyncio.run(main())
    except KeyboardInterrupt:
        _logger.info('KeyboardInterrupt received, shutting down...')
        shutdown_event.set()
