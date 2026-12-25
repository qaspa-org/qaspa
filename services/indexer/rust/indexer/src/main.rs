use clap::Parser;
use deadpool::managed::{Object, Pool, PoolError};
use log::{error, info, trace, warn};
use simply_kaspa_cli::cli_args::CliArgs;
use simply_kaspa_database::client::{KaspaDbClient, SCHEMA_VERSIONS};
use simply_kaspa_database::failure::Failure;
use simply_kaspa_indexer::address_mapping::{MapperLimits, run_mapper};
use simply_kaspa_indexer::blocks::fetch_blocks::{PoolSource, RawError, RawTiming, SourceLost, raw_pass};
use simply_kaspa_indexer::markers;
use simply_kaspa_indexer::recovery::{Backoff, Retry};
use simply_kaspa_indexer::settings::QaspaConfig;
use simply_kaspa_indexer::vars::{
    BoundIdentity, DbAnchors, chain_identity, initialize_chain_identity, raw_start, record_coverage, verify_expected_genesis,
};
use simply_kaspa_indexer::virtual_chain::process_virtual_chain::{SHUTDOWN_ACCEPTANCE, final_acceptance, run_acceptance};
use simply_kaspa_kaspad::manager::{KaspadManager, Rejection, SourceState, bootstrap};
use simply_kaspa_mapping::mapper::KaspaDbMapper;
use simply_kaspa_signal::signal_handler::SignalHandler;
use std::env;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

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
    info!("{} {}", env!("CARGO_PKG_NAME"), simply_kaspa_cli::cli_args::VERSION);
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
    // after the writer lock is taken again, no write commits until this binding is verified again (another writer
    // may have reset or rebound the index meanwhile)
    let binding = |network: &str| BoundIdentity { network: network.to_string(), expected_genesis: expected.clone() };
    if let Some(identity) = &identity {
        database.verify_binding_on_restore(binding(&identity.network))?;
    }

    // every pooled connection is admitted on itself against the trusted profile and the index position (I1.2)
    let new_pool = || {
        let anchors = Arc::new(DbAnchors(database.clone()));
        let manager = KaspadManager::new(config.kaspad_hosts.clone(), config.profile.clone(), anchors);
        Pool::<KaspadManager>::builder(manager).max_size(10).build().map_err(|e| e.to_string())
    };
    let mut kaspad_pool = new_pool()?;
    let signal_handler = SignalHandler::new().spawn();
    // the binding is valid for this configuration: map the stored backlog while no node is verified yet (Python main)
    let mut mapper = identity.is_some().then(|| spawn_mapper(&database, &signal_handler));
    let bound = identity.is_some().then_some(&database);
    let Some(node) = wait_node(&kaspad_pool, &signal_handler, bound, &mut mapper).await? else {
        stop_mapper(mapper).await?;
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
            // the operator marker of the Python writer (RUNBOOK start-indexer waits for it): bootstrap proved it
            info!("Node has the expected genesis {expected}.");
            initialize_chain_identity(&database, &b, &expected).await?;
            database.verify_binding_on_restore(binding(&b.network))?;
            info!(
                "Bound the index to {} from {} (from genesis: {}, backfill target DAA {})",
                b.network, b.start, b.from_genesis, b.target_daa
            );
            // connections admitted for an unbound index are not reused: every one is verified against the binding
            kaspad_pool.close();
            kaspad_pool = new_pool()?;
            mapper = Some(spawn_mapper(&database, &signal_handler)); // only on an index with an established identity
            let Some(node) = wait_node(&kaspad_pool, &signal_handler, Some(&database), &mut mapper).await? else {
                return stop_mapper(mapper).await;
            };
            drop(node);
            b.start
        }
    };
    // raw replay and acceptance both start at the durable accepted cursor (or the bound history start), I1.3
    info!("Start hash: {cursor}; verified kaspad for the bound index");
    // the operator marker (run.sh, integrated.sh, pilot.sh `indexer_ready`): the SIGTERM/SIGINT handlers are installed
    // and the identity check passed; TERM/KILL may be sent from here on
    info!("{}", markers::READY);
    // acceptance runs beside the raw walk, woken after every raw commit and idle poll (Python main/SourceFollower)
    let wake = Arc::new(Notify::new());
    let mut acceptance = {
        let (mut source, database, wake) = (PoolSource::new(kaspad_pool.clone()), database.clone(), wake.clone());
        tokio::spawn(async move { run_acceptance(&mut source, &database, &wake, Retry::default()).await })
    };
    let raw = follow_raw(PoolSource::new(kaspad_pool.clone()), &database, &signal_handler, &expected, &wake);
    tokio::pin!(raw);
    let mut mapper = mapper.expect("the mapper runs on every bound index");
    // a task that fails ends the process nonzero; the others stop with it (F51 task failure propagation)
    let mut mapper_stopped = false;
    loop {
        tokio::select! {
            r = &mut raw => match r {
                Ok(()) => break,
                Err(e) => {
                    acceptance.abort();
                    mapper.abort();
                    return Err(e);
                }
            },
            r = &mut acceptance => {
                mapper.abort();
                return Err(match r {
                    Ok(Err(e)) => e,
                    Ok(Ok(())) => "the acceptance task stopped".into(),
                    Err(e) => format!("the acceptance task failed: {e}"),
                });
            }
            r = &mut mapper, if !mapper_stopped => match r {
                Ok(Ok(())) => mapper_stopped = true, // stopped by SIGTERM/SIGINT; the raw loop stores its cluster
                failed => {
                    acceptance.abort();
                    return Err(joined("the address mapper", failed));
                }
            },
        }
    }
    // SIGTERM/SIGINT: the staged cluster is stored; at most one bounded acceptance attempt follows (#55 00fba229)
    final_acceptance(acceptance, &mut PoolSource::new(kaspad_pool), &database, SHUTDOWN_ACCEPTANCE).await;
    if !mapper_stopped {
        stop_mapper(Some(mapper)).await?;
    }
    info!("{}", markers::STOPPED);
    Ok(())
}

/// `verified_node` while the mapper already runs: a mapper that fails meanwhile ends the start with its error. One
/// that stopped (SIGTERM/SIGINT) leaves the wait to notice the stop itself, after its source-gap write.
async fn wait_node(
    pool: &Pool<KaspadManager>,
    signal: &SignalHandler,
    bound: Option<&KaspaDbClient>,
    mapper: &mut Option<JoinHandle<Result<(), String>>>,
) -> Result<Option<Object<KaspadManager>>, String> {
    let wait = verified_node(pool, signal, bound);
    tokio::pin!(wait);
    let Some(running) = mapper else { return wait.await };
    tokio::select! {
        node = &mut wait => node,
        r = running => {
            *mapper = None;
            match r {
                // the mapper stops only on a stop request; a node admitted after it is not used (independent review,
                // second pass L1: the start went on without its mapper and panicked)
                Ok(Ok(())) => Ok(wait.await?.filter(|_| !signal.is_shutdown())),
                failed => Err(joined("the address mapper", failed)),
            }
        }
    }
}

/// The address mapper beside raw ingestion and acceptance (Python: a thread started once the binding is valid).
fn spawn_mapper(database: &KaspaDbClient, signal: &SignalHandler) -> JoinHandle<Result<(), String>> {
    let (database, signal) = (database.clone(), signal.clone());
    tokio::spawn(async move { run_mapper(&database, &signal, MapperLimits::default(), Retry::default()).await })
}

/// After SIGTERM/SIGINT the mapper ends at its next pass boundary; a pass still running after `MAPPER_STOP` is
/// cancelled (it rolls back and the next process repeats it).
const MAPPER_STOP: Duration = Duration::from_secs(10);

async fn stop_mapper(mapper: Option<JoinHandle<Result<(), String>>>) -> Result<(), String> {
    let Some(mut mapper) = mapper else { return Ok(()) };
    match tokio::time::timeout(MAPPER_STOP, &mut mapper).await {
        Ok(Ok(Ok(()))) => Ok(()),
        Ok(failed) => Err(joined("the address mapper", failed)),
        Err(_) => {
            mapper.abort();
            warn!("The address mapper did not stop within {MAPPER_STOP:?}; its pass is rolled back");
            Ok(())
        }
    }
}

fn joined(task: &str, r: Result<Result<(), String>, tokio::task::JoinError>) -> String {
    match r {
        Ok(Err(e)) => e,
        Ok(Ok(())) => format!("{task} stopped"),
        Err(e) => format!("{task} failed: {e}"),
    }
}

/// The raw walk from the durable cursor, resumed from the durable cursor after the verified source is lost (Python
/// `SourceFollower.run`/`reconnect`): staged blocks of the lost source are dropped, the acceptance coverage names the
/// source state, and every endpoint is admitted again against the binding and the expected genesis. A transient
/// database failure also drops the staged blocks and resumes from the durable cursor after a bounded backoff (the
/// process survives a database outage or restart); only an invariant violation is returned. SIGTERM/SIGINT store the
/// staged cluster and stop. `wake` is acceptance's wake-up after each raw commit and idle poll.
async fn follow_raw(
    mut source: PoolSource,
    database: &KaspaDbClient,
    signal: &SignalHandler,
    expected: &str,
    wake: &Notify,
) -> Result<(), String> {
    let mapper = KaspaDbMapper::new();
    let mut backoff = Backoff::new(Retry::default());
    loop {
        let failed = match raw_pass(&mut source, database, &mapper, signal, RawTiming::default(), wake).await {
            Ok(()) => {
                info!("The raw loop stopped: the staged blocks are stored.");
                return Ok(());
            }
            Err(RawError::Source(lost)) => match reconnect(&source, database, signal, expected, &lost).await {
                Ok(true) => return Ok(()),
                Ok(false) => continue,
                Err(e) => e,
            },
            Err(e) => e,
        };
        match failed {
            RawError::Database(e) => {
                warn!(
                    "Raw ingestion stopped on a transient database error ({e}); staged blocks are fetched again from the durable cursor"
                );
                if backoff.recover(database, Some(signal)).await? {
                    return Ok(());
                }
            }
            e => return Err(e.to_string()),
        }
    }
}

fn read(e: sqlx::Error) -> Failure {
    Failure::sql("index metadata cannot be read", e)
}

/// After the verified source was lost: name it in the coverage, then wait for an endpoint verified again against the
/// binding and the expected genesis. `Ok(true)` if a stop was requested.
async fn reconnect(
    source: &PoolSource,
    database: &KaspaDbClient,
    signal: &SignalHandler,
    expected: &str,
    lost: &SourceLost,
) -> Result<bool, RawError> {
    error!("Lost the verified kaspad source ({lost}); reconnecting from the durable cursor");
    record_coverage(database, "acceptance", &format!("source_{}", lost.state.as_str())).await?;
    if signal.pause(Duration::from_secs(1)).await {
        return Ok(true);
    }
    verify_expected_genesis(&mut *database.pool().acquire().await.map_err(read)?, expected).await?;
    let Some(node) = verified_node(&source.0, signal, Some(database)).await.map_err(RawError::Fatal)? else { return Ok(true) };
    drop(node);
    // the Python writer's marker (SourceFollower), with the durable cursor the next raw pass starts from (run.sh reads it)
    let (cursor, _) = raw_start(&mut *database.pool().acquire().await.map_err(read)?).await?;
    info!("Verified kaspad source available again; resuming from cursor {cursor}");
    Ok(false)
}

/// Wait for an admitted connection (Python main: no verified endpoint yet, keep waiting, stop on SIGTERM/SIGINT). A
/// database read error while classifying is not a source state: while the database is unavailable (transient) it is
/// waited out, otherwise refused. On a bound index, readiness must not outlive the source: the acceptance gap names
/// the source state (F14).
async fn verified_node(
    pool: &Pool<KaspadManager>,
    signal: &SignalHandler,
    bound: Option<&KaspaDbClient>,
) -> Result<Option<Object<KaspadManager>>, String> {
    loop {
        let state = match pool.get().await {
            Ok(node) => return Ok(Some(node)),
            Err(PoolError::Backend(r)) if r.state == SourceState::IndexUnreadable => match bound {
                Some(database) if index_unavailable(database).await? => {
                    info!("The index cannot be read ({r}); waiting for the database");
                    r.state
                }
                _ => return Err(r.to_string()),
            },
            Err(PoolError::Backend(r)) => {
                info!("No verified synced indexed node yet ({r}). Waiting...");
                r.state
            }
            Err(e) => {
                info!("No verified synced indexed node yet ({e}). Waiting...");
                SourceState::Unavailable
            }
        };
        if let Some(database) = bound.filter(|_| state != SourceState::IndexUnreadable) {
            match record_coverage(database, "acceptance", &format!("source_{}", state.as_str())).await {
                Err(f) if !f.transient => return Err(f.message),
                Err(f) => warn!("The source gap cannot be recorded yet ({f})"),
                Ok(()) => {}
            }
        }
        for _ in 0..10 {
            if signal.is_shutdown() {
                return Ok(None);
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }
}

/// Whether the index metadata is unreadable only for a transient reason (the database is down or restarting).
async fn index_unavailable(database: &KaspaDbClient) -> Result<bool, String> {
    let read = async { chain_identity(&mut *database.pool().acquire().await.map_err(read)?).await };
    match read.await {
        Ok(_) => Ok(false),
        Err(f) if f.transient => Ok(true),
        Err(f) => Err(f.message),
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

fn configure_logging(cli_args: &CliArgs) {
    env_logger::Builder::new()
        .target(env_logger::Target::Stdout)
        .format_target(false)
        .format_timestamp_millis()
        .parse_filters(&cli_args.log_level)
        .write_style(if cli_args.log_no_color { env_logger::WriteStyle::Never } else { env_logger::WriteStyle::Always })
        .init();
}
