use clap::Parser;
use deadpool::managed::{Object, Pool, PoolError};
use futures_util::future::try_join_all;
use kaspa_hashes::Hash as KaspaHash;
use kaspa_rpc_core::api::rpc::RpcApi;
use log::{error, info, trace};
use simply_kaspa_cli::cli_args::{CliArgs, CliDisable};
use simply_kaspa_database::client::{KaspaDbClient, SCHEMA_VERSIONS};
use simply_kaspa_indexer::blocks::fetch_blocks::{PoolSource, RawError, RawTiming, RawWalk, run_raw};
use simply_kaspa_indexer::checkpoint::{CheckpointBlock, CheckpointOrigin};
use simply_kaspa_indexer::settings::{QaspaConfig, Settings};
use simply_kaspa_indexer::vars::{
    DbAnchors, chain_identity, initialize_chain_identity, raw_start, record_coverage, verify_expected_genesis,
};
use simply_kaspa_indexer::virtual_chain::fetch_virtual_chain::fetch_virtual_chain;
use simply_kaspa_indexer::virtual_chain::process_virtual_chain::process_virtual_chain;
use simply_kaspa_indexer::web::model::metrics::Metrics;
use simply_kaspa_kaspad::manager::{KaspadManager, Rejection, SourceState, bootstrap};
use simply_kaspa_mapping::mapper::KaspaDbMapper;
use simply_kaspa_signal::signal_handler::SignalHandler;
use std::env;
use std::future::Future;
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
    let mut database =
        KaspaDbClient::new(&config.database_url, pool_size).await.map_err(|e| format!("Database connection FAILED: {e}"))?;
    // Goose (`api migrate`) owns the schema: read its version, never create, upgrade or drop anything (U09)
    info!("Database schema version {}.", database.require_schema(SCHEMA_VERSIONS).await?);
    // one writer per database, on a dedicated session; every write below is fenced against a successor (F04/F05)
    database.hold_writer_lock().await?;

    // the persisted binding is checked before any node request or write (F06/F07; Python main order)
    let expected = config.profile.genesis.to_string();
    let identity = {
        let mut c = database.pool().acquire().await.map_err(|e| format!("index metadata cannot be read: {e}"))?;
        let identity = chain_identity(&mut c).await?;
        verify_expected_genesis(&mut c, &expected).await?;
        identity
    };

    // every pooled connection is admitted on itself against the trusted profile and the index position (I1.2)
    let new_pool = || {
        let anchors = Arc::new(DbAnchors(database.clone()));
        let manager = KaspadManager::new(config.kaspad_hosts.clone(), config.profile.clone(), anchors);
        Pool::<KaspadManager>::builder(manager).max_size(10).build().map_err(|e| e.to_string())
    };
    let mut kaspad_pool = new_pool()?;
    let signal_handler = SignalHandler::new().spawn();
    let bound = identity.is_some().then_some(&database);
    let Some(node) = verified_node(&kaspad_pool, &signal_handler, bound).await? else {
        info!("Shutdown requested while no endpoint was usable; nothing was indexed.");
        return Ok(());
    };
    drop(node);
    let cursor = match identity {
        Some(identity) => identity.cursor,
        None => {
            // history start, genesis proof and sink target are read together on one verified connection
            let trust = &config.profile;
            let b = verified_operation(&kaspad_pool, |n| async move { bootstrap(&n.client, trust).await }).await?;
            initialize_chain_identity(&database, &b, &expected).await?;
            info!(
                "Bound the index to {} from {} (from genesis: {}, backfill target DAA {})",
                b.network, b.start, b.from_genesis, b.target_daa
            );
            // connections admitted for an unbound index are not reused: every one is verified against the binding
            kaspad_pool.close();
            kaspad_pool = new_pool()?;
            let Some(node) = verified_node(&kaspad_pool, &signal_handler, Some(&database)).await? else { return Ok(()) };
            drop(node);
            b.start
        }
    };
    // raw replay and acceptance both start at the durable accepted cursor (or the bound history start), I1.3
    info!("Start hash: {cursor}; verified kaspad for the bound index");
    follow_raw(&cli_args, PoolSource(kaspad_pool), &database, &signal_handler, &expected).await
}

/// The raw walk from the durable cursor, resumed from the durable cursor after the verified source is lost (Python
/// `SourceFollower.run`/`reconnect`): staged blocks of the lost source are dropped, the acceptance coverage names the
/// source state, and every endpoint is admitted again against the binding and the expected genesis. SIGTERM/SIGINT
/// store the staged cluster and stop. Acceptance is not run yet (I3): nothing here claims coverage.
async fn follow_raw(
    cli_args: &CliArgs,
    mut source: PoolSource,
    database: &KaspaDbClient,
    signal: &SignalHandler,
    expected: &str,
) -> Result<(), String> {
    let mapper = KaspaDbMapper::new(cli_args.clone());
    let read = |e: sqlx::Error| format!("index metadata cannot be read: {e}");
    loop {
        let (start, anchor) = raw_start(&mut *database.pool().acquire().await.map_err(read)?).await?;
        let mut walk = RawWalk::new(start, anchor);
        match run_raw(&mut source, &mut walk, database, &mapper, signal, RawTiming::default()).await {
            Ok(()) => {
                info!("Shutdown complete: the staged blocks are stored.");
                return Ok(());
            }
            Err(RawError::Fatal(e)) => return Err(e),
            Err(RawError::Source(lost)) => {
                error!("Lost the verified kaspad source ({lost}); reconnecting from the durable cursor");
                record_coverage(database, "acceptance", &format!("source_{}", lost.state.as_str())).await?;
                if signal.pause(Duration::from_secs(1)).await {
                    return Ok(());
                }
                verify_expected_genesis(&mut *database.pool().acquire().await.map_err(read)?, expected).await?;
                let Some(node) = verified_node(&source.0, signal, Some(database)).await? else { return Ok(()) };
                drop(node);
                info!("Verified kaspad source available again; resuming from the durable cursor");
            }
        }
    }
}

/// Wait for an admitted connection (Python main: no verified endpoint yet, keep waiting, stop on SIGTERM/SIGINT). A
/// database read error while classifying is not a source state: refuse.
/// On a bound index, readiness must not outlive the source: the acceptance gap names the source state (F14).
async fn verified_node(
    pool: &Pool<KaspadManager>,
    signal: &SignalHandler,
    bound: Option<&KaspaDbClient>,
) -> Result<Option<Object<KaspadManager>>, String> {
    loop {
        let state = match pool.get().await {
            Ok(node) => return Ok(Some(node)),
            Err(PoolError::Backend(r)) if r.state == SourceState::IndexUnreadable => return Err(r.to_string()),
            Err(PoolError::Backend(r)) => {
                info!("No verified kaspad yet ({r}). Waiting...");
                r.state
            }
            Err(e) => {
                info!("No verified kaspad yet ({e}). Waiting...");
                SourceState::Unavailable
            }
        };
        if let Some(database) = bound {
            record_coverage(database, "acceptance", &format!("source_{}", state.as_str())).await?;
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

#[allow(dead_code)] // the upstream acceptance pipeline, adapted in I3 (raw ingestion runs in `follow_raw`, I2)
async fn start_processing(
    cli_args: CliArgs,
    kaspad_pool: Pool<KaspadManager, Object<KaspadManager>>,
    database: KaspaDbClient,
    cursor: KaspaHash,
) {
    let signal_handler = SignalHandler::new().spawn();
    let net_bps = 10;
    let net_tps_max = net_bps as u16 * 300;
    info!("Assuming {} block(s) per second for cache sizes", net_bps);

    // Qaspa: both start at the validated durable cursor; never the pruning point or virtual tip, never upstream keys
    let block_checkpoint = cursor;
    let vcp_checkpoint = cursor;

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

    let mapper = KaspaDbMapper::new(cli_args.clone());

    let settings = Settings { cli_args: cli_args.clone(), net_bps, net_tps_max, block_checkpoint, vcp_checkpoint };

    let mut metrics = Metrics::new(env!("CARGO_PKG_NAME").to_string(), cli_args.version(), cli_args.commit_id());
    metrics.settings = Some(settings.clone());
    metrics.block_checkpoint.origin = Some(format!("{:?}", block_checkpoint_block.origin));
    metrics.block_checkpoint.block = Some(block_checkpoint_block.into());
    metrics.vcp_checkpoint.origin = Some(format!("{:?}", vcp_checkpoint_block.origin));
    metrics.vcp_checkpoint.block = Some(vcp_checkpoint_block.into());
    metrics.components.transaction_processor.enabled = !settings.cli_args.is_disabled(CliDisable::TransactionProcessing);
    metrics.components.virtual_chain_processor.enabled = !settings.cli_args.is_disabled(CliDisable::VirtualChainProcessing);
    metrics.components.virtual_chain_processor.only_blocks = settings.cli_args.is_disabled(CliDisable::TransactionAcceptance);
    let metrics = Arc::new(RwLock::new(metrics));

    // no web listener (U12) and no runtime pruning (U10): neither is part of the Qaspa writer
    // the raw walk and its one raw unit replace the upstream fetcher and workers (I2.2); wired in I2.4
    let mut tasks = vec![];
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
