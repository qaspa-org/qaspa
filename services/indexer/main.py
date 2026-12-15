import asyncio
import logging
import os
import signal
import threading

from SourceFollower import SourceFollower, SOURCE_ERRORS
from config import config
from TxAddrMappingUpdater import TxAddrMappingUpdater
from VirtualChainProcessor import VirtualChainProcessor
from dbsession import require_schema, hold_writer_lock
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
hold_writer_lock()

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
shutdown_event = threading.Event()


client.identity = KeyValueStore.anchor
client.stored_block = KeyValueStore.block_stored
client.expected_genesis = os.getenv("EXPECTED_GENESIS_HASH", "").strip().lower()


tx_addr_mapping_updater = TxAddrMappingUpdater()
tx_addr_mapping_updater.shutdown_event = shutdown_event


def start_mapper():
    threading.Thread(target=tx_addr_mapping_updater.loop, daemon=True, name="TxAddrMappingUpdater").start()


def require_projections():
    """
    Balances, supply and address history are read from the derived utxos and address_tx tables, and the coverage
    claims (current_funds, address_history) assume both follow acceptance. With either projection disabled, acceptance
    would move the cursor past rows those tables never get (and enabling it later does not rebuild them), so refuse
    the configuration before anything is written.
    """
    disabled = [name for name, enabled in (("ENABLE_UTXO_TABLE", config.ENABLE_UTXO_TABLE),
                                           ("ENABLE_ADDRESS_TX", config.ENABLE_ADDRESS_TX)) if not enabled]
    if disabled:
        raise RuntimeError(f"{', '.join(disabled)} must be true: the index serves balances and address history from "
                           "these projections")


async def main(start_workers=start_mapper):
    """
    No worker that writes the database (the address mapper, the raw and acceptance loops) starts before the persisted
    binding is validated against this configuration: a refused start leaves the index exactly as it was.
    """
    require_projections()
    # Reject legacy/partial metadata before the first node request or any identity write.
    identity = KeyValueStore.chain_identity()
    # Check the durable expected Genesis for full and partial history before any endpoint is selected.
    # A pruned endpoint need not serve Genesis, but the existing index must still be bound to the configured one.
    expected = client.expected_genesis
    KeyValueStore.verify_expected_genesis(expected)
    if identity is not None:
        # the binding is valid for this configuration: map the stored backlog while no node is verified yet
        start_workers()
    await client.initialize_all()
    while client.status:  # no endpoint verified against the bound identity (or, unbound, none synced and indexed)
        _logger.info(f'No verified synced indexed node yet ({client.status}). Waiting...')
        if identity is not None:
            KeyValueStore.set_coverage("acceptance", f"source_{client.status}")
        # wait for a verified endpoint, but stop on SIGTERM/SIGINT (the loop's own handlers are not installed yet)
        for _ in range(60):
            if shutdown_event.is_set():
                _logger.info("Shutdown requested while no endpoint was usable; nothing was indexed.")
                return
            await asyncio.sleep(1)
        await client.initialize_all()

    expected_genesis = client.expected_genesis
    if identity is None:
        # Choose the history start and verify the expected genesis on the same node.
        network, start_hash, from_genesis, target_daa = await client.bootstrap_identity(expected_genesis)
        KeyValueStore.initialize_chain_identity(network, start_hash, from_genesis, target_daa, expected_genesis=expected_genesis)
        start_workers()  # the mapper runs only on an index with an established identity
        # All subsequent failovers must match the identity just committed.
        await client.initialize_all()
    else:
        _, start_hash = identity
    # bootstrap_identity verified the genesis; a bound index verifies every endpoint in initialize_all

    _logger.info(f"Start hash: {start_hash}, network: {KeyValueStore.get('network_name')}")

    # the raw loop (BlocksProcessor) and acceptance (VirtualChainProcessor); acceptance runs after each raw commit and
    # idle poll, and wake-ups during a running pass are coalesced, not dropped. The follower restarts the raw loop from
    # the durable cursor after the verified source is lost and a verified endpoint is back (bounded backoff).
    vcp = VirtualChainProcessor(client, start_hash)
    follower = SourceFollower(client, vcp)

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

    # The restart harness waits for this process to install its handlers before sending TERM/KILL.
    _logger.info("Indexer loop ready.")
    try:
        await follower.run(start_hash)
    except asyncio.CancelledError:
        bp = follower.bp
        if bp is not None and bp.blocks_to_add:
            await bp.commit_all()
        if vcp._task and not vcp._task.done():
            await vcp._task
        try:
            await vcp.yield_to_database()
        except SOURCE_ERRORS:  # stopped while no verified source answers: nothing more to apply
            _logger.info('No verified source for a final acceptance pass.')
        _logger.info('Shutdown complete.')
    except Exception:
        _logger.exception('Exception occured and script crashed..')
        if client.status:  # readiness must not outlive the source the index was following
            KeyValueStore.set_coverage("acceptance", f"source_{client.status}")
        raise


if __name__ == '__main__':
    def signal_handler(signum, frame):
        _logger.info(f'Received signal {signum}, initiating graceful shutdown...')
        shutdown_event.set()

    # Register signal handlers for graceful shutdown
    signal.signal(signal.SIGTERM, signal_handler)
    signal.signal(signal.SIGINT, signal_handler)

    # custom exception hook for thread
    def custom_hook(args):
        global tx_addr_mapping_updater
        # report the failure
        _logger.error(f'Thread failed: {args.exc_value}')
        thread = args[3]

        # check if TxAddrMappingUpdater
        if thread.name == 'TxAddrMappingUpdater' and not shutdown_event.is_set():
            start_mapper()  # it ran, so the binding was validated
            raise Exception("TxAddrMappingUpdater thread crashed.")


    # set the exception hook
    threading.excepthook = custom_hook

    # main() starts TxAddrMappingUpdater once the persisted binding is validated (the hook above restarts it)
    _logger.info('Starting main thread now.')

    try:
        asyncio.run(main())
    except KeyboardInterrupt:
        _logger.info('KeyboardInterrupt received, shutting down...')
        shutdown_event.set()
