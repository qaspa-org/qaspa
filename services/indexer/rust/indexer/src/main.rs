use clap::Parser;
use crossbeam_queue::ArrayQueue;
use deadpool::managed::{Object, Pool, PoolError};
use futures_util::future::try_join_all;
use kaspa_hashes::Hash as KaspaHash;
use kaspa_rpc_core::api::rpc::RpcApi;
use log::{error, info, trace, warn};
use simply_kaspa_cli::cli_args::{CliArgs, CliDisable};
use simply_kaspa_database::client::{KaspaDbClient, SCHEMA_VERSIONS};
use simply_kaspa_indexer::blocks::fetch_blocks::KaspaBlocksFetcher;
use simply_kaspa_indexer::blocks::process_blocks::process_blocks;
use simply_kaspa_indexer::checkpoint::{CheckpointBlock, CheckpointOrigin, process_checkpoints};
use simply_kaspa_indexer::settings::{QaspaConfig, Settings};
use simply_kaspa_indexer::transactions::process_transactions::process_transactions;
use simply_kaspa_indexer::vars::{DbAnchors, chain_identity, load_block_checkpoint, load_vcp_checkpoint};
use simply_kaspa_indexer::virtual_chain::fetch_virtual_chain::fetch_virtual_chain;
use simply_kaspa_indexer::virtual_chain::process_virtual_chain::process_virtual_chain;
use simply_kaspa_indexer::web::model::metrics::Metrics;
use simply_kaspa_kaspad::manager::{KaspadManager, Rejection, SourceState, bootstrap};
use simply_kaspa_mapping::mapper::KaspaDbMapper;
use simply_kaspa_signal::signal_handler::SignalHandler;
use std::env;
use std::future::Future;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{RwLock, mpsc};
use tokio::task;

#[tokio::main]
async fn main() {
    println!();
    println!("**************************************************************");
    println!("******************** Simply Kaspa Indexer ********************");
    println!("--------------------------------------------------------------");
    println!("----- https://github.com/supertypo/simply-kaspa-indexer/ -----");
    println!("--------------------------------------------------------------");
    let cli_args = CliArgs::parse();
    configure_logging(&cli_args);
    trace!("{:?}", cli_args);
    if let Err(e) = run(cli_args).await {
        error!("Refusing to start: {e}");
        std::process::exit(1);
    }
}

/// Everything here is checked before any index write; a refusal leaves the database exactly as it was (F01–F03).
async fn run(cli_args: CliArgs) -> Result<(), String> {
    if !(0.1..=10.0).contains(&cli_args.batch_scale) {
        return Err("Invalid batch-scale".to_string());
    }
    if !(1..=10).contains(&cli_args.batch_concurrency) {
        return Err("Invalid batch-concurrency".to_string());
    }
    info!("{} {}", env!("CARGO_PKG_NAME"), cli_args.version());
    let config = QaspaConfig::from_env(|key| env::var(key).ok())?;
    info!("{config:?}");

    let pool_size = cli_args.batch_concurrency as u32 * 10;
    let database =
        KaspaDbClient::new(&config.database_url, pool_size).await.map_err(|e| format!("Database connection FAILED: {e}"))?;
    // Goose (`api migrate`) owns the schema: read its version, never create, upgrade or drop anything (U09)
    info!("Database schema version {}.", database.require_schema(SCHEMA_VERSIONS).await?);

    // every pooled connection is admitted on itself against the trusted profile and the index position (I1.2)
    let manager = KaspadManager::new(config.kaspad_hosts.clone(), config.profile.clone(), Arc::new(DbAnchors(database.clone())));
    let kaspad_pool: Pool<KaspadManager> = Pool::builder(manager).max_size(10).build().map_err(|e| e.to_string())?;
    let signal_handler = SignalHandler::new().spawn();
    let Some(node) = verified_node(&kaspad_pool, &signal_handler).await? else {
        info!("Shutdown requested while no endpoint was usable; nothing was indexed.");
        return Ok(());
    };
    info!("Verified kaspad {} (epoch {})", node.host, node.epoch);
    drop(node);
    let mut c = database.pool().acquire().await.map_err(|e| e.to_string())?;
    if chain_identity(&mut c).await?.is_none() {
        let trust = &config.profile;
        let b = verified_operation(&kaspad_pool, |n| async move { bootstrap(&n.client, trust).await }).await?;
        info!("Bootstrap read on one verified connection: {b:?}");
    }
    Err("the writer pipeline is not adapted yet (I2); stopping before any index write".to_string())
}

/// Wait for an admitted connection (Python main: no verified endpoint yet, keep waiting, stop on SIGTERM/SIGINT). A
/// database read error while classifying is not a source state: refuse.
async fn verified_node(pool: &Pool<KaspadManager>, signal: &SignalHandler) -> Result<Option<Object<KaspadManager>>, String> {
    loop {
        match pool.get().await {
            Ok(node) => return Ok(Some(node)),
            Err(PoolError::Backend(r)) if r.state == SourceState::IndexUnreadable => return Err(r.to_string()),
            Err(PoolError::Backend(r)) => info!("No verified kaspad yet ({r}). Waiting..."),
            Err(e) => info!("No verified kaspad yet ({e}). Waiting..."),
        }
        for _ in 0..10 {
            if signal.is_shutdown() {
                return Ok(None);
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }
}

/// One whole read on one verified connection; a transport failure discards it and retries on a newly admitted
/// connection, bounded (Python `_operation`: 3 attempts, 0.3 s doubling). Any other rejection is final.
async fn verified_operation<T, F, Fut>(pool: &Pool<KaspadManager>, body: F) -> Result<T, String>
where
    F: Fn(Object<KaspadManager>) -> Fut,
    Fut: Future<Output = Result<T, Rejection>>,
{
    let mut last = String::new();
    for attempt in 0..3u32 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(300 << (attempt - 1))).await;
        }
        let node = pool.get().await.map_err(|e| e.to_string())?;
        let host = node.host.clone();
        match body(node).await {
            Ok(result) => return Ok(result),
            Err(r) if r.state == SourceState::Unavailable => last = format!("{host} {r}"),
            Err(r) => return Err(format!("{host} {r}")),
        }
    }
    Err(format!("no stable verified kaspad ({last})"))
}

#[allow(dead_code)] // the upstream pipeline, wired again once raw ingestion is adapted (I2)
async fn start_processing(cli_args: CliArgs, kaspad_pool: Pool<KaspadManager, Object<KaspadManager>>, database: KaspaDbClient) {
    let signal_handler = SignalHandler::new().spawn();

    let block_dag_info = loop {
        if signal_handler.is_shutdown() {
            return;
        }
        if let Ok(kaspad) = kaspad_pool.get().await
            && let Ok(bdi) = kaspad.get_block_dag_info().await
        {
            break bdi;
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    };

    let net_bps = 10;
    let net_tps_max = net_bps as u16 * 300;
    info!("Assuming {} block(s) per second for cache sizes", net_bps);

    let block_checkpoint: KaspaHash;
    if let Ok(saved_block_checkpoint) = load_block_checkpoint(&database).await {
        block_checkpoint = KaspaHash::from_str(saved_block_checkpoint.as_str()).expect("Saved block_checkpoint is invalid!");
        info!("Starting from block_checkpoint {}", block_checkpoint);
    } else {
        block_checkpoint = block_dag_info.pruning_point_hash;
        warn!("Block checkpoint not found, starting from pruning_point {}", block_checkpoint);
    }

    let vcp_checkpoint: KaspaHash;
    if let Ok(saved_vcp_checkpoint) = load_vcp_checkpoint(&database).await {
        vcp_checkpoint = KaspaHash::from_str(saved_vcp_checkpoint.as_str()).expect("Saved vcp_checkpoint is invalid!");
        info!("Starting from vcp_checkpoint {}", vcp_checkpoint);
    } else {
        vcp_checkpoint = block_checkpoint;
        info!("VCP starting from block_checkpoint {}", vcp_checkpoint);
    }

    let fetch_checkpoint_block = async |hash: KaspaHash| -> CheckpointBlock {
        let block = kaspad_pool.get().await.unwrap().get_block(hash, false).await.expect(
            "Failed to fetch checkpoint block from kaspad. \
                The block may have been pruned. Connect to an archive node, \
",
        );
        CheckpointBlock {
            origin: CheckpointOrigin::Initial,
            hash: block.header.hash.into(),
            timestamp: block.header.timestamp,
            daa_score: block.header.daa_score,
            blue_score: block.header.blue_score,
        }
    };
    let block_checkpoint_block = fetch_checkpoint_block(block_checkpoint).await;
    let vcp_checkpoint_block = fetch_checkpoint_block(vcp_checkpoint).await;

    let queue_capacity = (cli_args.batch_scale * 1000f64) as usize;
    let blocks_queue = Arc::new(ArrayQueue::new(queue_capacity));
    let txs_queue = Arc::new(ArrayQueue::new(queue_capacity));
    let checkpoint_queue = Arc::new(ArrayQueue::new(30000));

    let mapper = KaspaDbMapper::new(cli_args.clone());

    let settings = Settings { cli_args: cli_args.clone(), net_bps, net_tps_max, block_checkpoint, vcp_checkpoint };

    let mut metrics = Metrics::new(env!("CARGO_PKG_NAME").to_string(), cli_args.version(), cli_args.commit_id());
    metrics.settings = Some(settings.clone());
    metrics.queues.blocks_capacity = blocks_queue.capacity() as u64;
    metrics.queues.transactions_capacity = txs_queue.capacity() as u64;
    metrics.block_checkpoint.origin = Some(format!("{:?}", block_checkpoint_block.origin));
    metrics.block_checkpoint.block = Some(block_checkpoint_block.into());
    metrics.vcp_checkpoint.origin = Some(format!("{:?}", vcp_checkpoint_block.origin));
    metrics.vcp_checkpoint.block = Some(vcp_checkpoint_block.into());
    metrics.components.transaction_processor.enabled = !settings.cli_args.is_disabled(CliDisable::TransactionProcessing);
    metrics.components.virtual_chain_processor.enabled = !settings.cli_args.is_disabled(CliDisable::VirtualChainProcessing);
    metrics.components.virtual_chain_processor.only_blocks = settings.cli_args.is_disabled(CliDisable::TransactionAcceptance);
    let metrics = Arc::new(RwLock::new(metrics));

    // no web listener (U12) and no runtime pruning (U10): neither is part of the Qaspa writer
    let mut block_fetcher = KaspaBlocksFetcher::new(
        settings.clone(),
        signal_handler.clone(),
        metrics.clone(),
        kaspad_pool.clone(),
        blocks_queue.clone(),
        txs_queue.clone(),
    );

    let mut tasks = vec![
        task::spawn(async move { block_fetcher.start().await }),
        task::spawn(process_blocks(
            settings.clone(),
            signal_handler.clone(),
            metrics.clone(),
            blocks_queue.clone(),
            checkpoint_queue.clone(),
            database.clone(),
            mapper.clone(),
        )),
        task::spawn(process_checkpoints(
            settings.clone(),
            signal_handler.clone(),
            metrics.clone(),
            checkpoint_queue.clone(),
            database.clone(),
        )),
    ];
    if !settings.cli_args.is_disabled(CliDisable::TransactionProcessing) {
        tasks.push(task::spawn(process_transactions(
            settings.clone(),
            signal_handler.clone(),
            metrics.clone(),
            txs_queue.clone(),
            checkpoint_queue.clone(),
            database.clone(),
            mapper.clone(),
        )))
    }
    if !settings.cli_args.is_disabled(CliDisable::VirtualChainProcessing) {
        let (vcp_sender, vcp_receiver) = mpsc::channel(1);
        tasks.push(task::spawn(fetch_virtual_chain(
            settings.clone(),
            signal_handler.clone(),
            metrics.clone(),
            kaspad_pool.clone(),
            vcp_sender,
        )));
        tasks.push(task::spawn(process_virtual_chain(
            settings.clone(),
            signal_handler.clone(),
            metrics.clone(),
            database.clone(),
            mapper.clone(),
            vcp_receiver,
        )));
    }

    try_join_all(tasks).await.unwrap();
}

fn configure_logging(cli_args: &CliArgs) {
    env_logger::Builder::new()
        .target(env_logger::Target::Stdout)
        .format_target(false)
        .format_timestamp_millis()
        .parse_filters(&cli_args.log_level)
        .write_style(if cli_args.log_no_color { env_logger::WriteStyle::Never } else { env_logger::WriteStyle::Always })
        .init();
}
