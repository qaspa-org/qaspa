use std::{fs, io, path::PathBuf, process::exit, sync::Arc, time::Duration};

use async_channel::unbounded;
use kaspa_build_info::git;
use kaspa_consensus_core::{
    config::ConfigBuilder,
    constants::TRANSIENT_BYTE_TO_MASS_FACTOR,
    errors::config::{ConfigError, ConfigResult},
    mining_rules::MiningRules,
};
use kaspa_consensus_notify::{root::ConsensusNotificationRoot, service::NotifyService};
use kaspa_core::{core::Core, debug, info, warn};
use kaspa_core::{kaspad_env::version, task::tick::TickService};
use kaspa_database::{
    prelude::{CachePolicy, DbOpenError, DbWriter, DirectDbWriter, RocksDbPreset},
    registry::DatabaseStorePrefixes,
};
use kaspa_grpc_server::service::GrpcService;
use kaspa_notify::{address::tracker::Tracker, subscription::context::SubscriptionContext};
use kaspa_p2p_lib::Hub;
use kaspa_p2p_mining::rule_engine::MiningRuleEngine;
use kaspa_rpc_service::service::RpcCoreService;
use kaspa_system_info::SystemInfo;
use kaspa_txscript::caches::TxScriptCacheCounters;
use kaspa_utils::networking::ContextualNetAddress;
use kaspa_utils_tower::counters::TowerConnectionCounters;

use kaspa_addressmanager::AddressManager;
use kaspa_consensus::{
    consensus::factory::MultiConsensusManagementStore, model::stores::headers::DbHeadersStore, pipeline::monitor::ConsensusMonitor,
};
use kaspa_consensus::{
    consensus::factory::{Factory as ConsensusFactory, LATEST_DB_VERSION},
    params::{OverrideParams, Params},
    pipeline::ProcessingCounters,
};
use kaspa_consensusmanager::ConsensusManager;
use kaspa_core::task::runtime::AsyncRuntime;
use kaspa_index_processor::service::IndexService;
use kaspa_mining::{
    MiningCounters,
    manager::{MiningManager, MiningManagerProxy},
    monitor::MiningMonitor,
};
use kaspa_p2p_flows::{flow_context::FlowContext, service::P2pService};

use kaspa_perf_monitor::{builder::Builder as PerfMonitorBuilder, counters::CountersSnapshot};
use kaspa_utxoindex::{UtxoIndex, api::UtxoIndexProxy};
use kaspa_wrpc_server::service::{Options as WrpcServerOptions, WebSocketCounters as WrpcServerCounters, WrpcEncoding, WrpcService};

/// Desired soft FD limit that needs to be configured
/// for the kaspad process.
pub const DESIRED_DAEMON_SOFT_FD_LIMIT: u64 = 8 * 1024;
/// Minimum acceptable soft FD limit for the kaspad
/// process. (Rusty Kaspa will operate with the minimal
/// acceptable limit of `4096`, but a setting below
/// this value may impact the database performance).
pub const MINIMUM_DAEMON_SOFT_FD_LIMIT: u64 = 4 * 1024;

/// If set, the retention period days must be at least this value
/// (otherwise it is meaningless since pruning periods are typically at least 2 days long)
const MINIMUM_RETENTION_PERIOD_DAYS: f64 = 2.0;
const ONE_GIGABYTE: f64 = 1_000_000_000.0;

use crate::{args::Args, profile};

const DEFAULT_DATA_DIR: &str = "datadir";
const CONSENSUS_DB: &str = "consensus";
const UTXOINDEX_DB: &str = "utxoindex";
const META_DB: &str = "meta";
const META_DB_FILE_LIMIT: i32 = 5;
const DEFAULT_LOG_DIR: &str = "logs";

fn get_home_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    return dirs::data_local_dir().unwrap();
    #[cfg(not(target_os = "windows"))]
    return dirs::home_dir().unwrap();
}

/// Get the default application directory.
pub fn get_app_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    return get_home_dir().join("rusty-kaspa");
    #[cfg(not(target_os = "windows"))]
    return get_home_dir().join(".rusty-kaspa");
}

pub fn validate_args(args: &Args) -> ConfigResult<()> {
    args.validate_pq_network().map_err(|_| ConfigError::InvalidPqProfile)?;
    validate_runtime_args(args)
}

fn validate_runtime_args(args: &Args) -> ConfigResult<()> {
    #[cfg(feature = "devnet-prealloc")]
    {
        if args.num_prealloc_utxos.is_some() && !(args.devnet || args.simnet) {
            return Err(ConfigError::PreallocUtxosOnNonDevnet);
        }

        if args.prealloc_address.is_some() ^ args.num_prealloc_utxos.is_some() {
            return Err(ConfigError::MissingPreallocNumOrAddress);
        }
    }

    if !args.connect_peers.is_empty() && !args.add_peers.is_empty() {
        return Err(ConfigError::MixedConnectAndAddPeers);
    }
    if args.logdir.is_some() && args.no_log_files {
        return Err(ConfigError::MixedLogDirAndNoLogFiles);
    }
    if args.ram_scale < 0.1 {
        return Err(ConfigError::RamScaleTooLow);
    }
    if args.ram_scale > 10.0 {
        return Err(ConfigError::RamScaleTooHigh);
    }
    if args.max_tracked_addresses > Tracker::MAX_ADDRESS_UPPER_BOUND {
        return Err(ConfigError::MaxTrackedAddressesTooHigh(Tracker::MAX_ADDRESS_UPPER_BOUND));
    }
    Ok(())
}

/// Read-only startup preflight, shared by the CLI runtime and embedded daemon.
/// In particular, --yes and --reset-db cannot approve a different PQ identity.
pub fn validate_startup(args: &Args) -> io::Result<()> {
    args.validate_pq_network()?;
    validate_runtime_args(args).map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    let directory = data_dir(args);
    let Some(params) = args.pq_params() else {
        return profile::check(&directory, None).map(|_| ());
    };
    params.pq_payment_context().map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    let expected = profile::identity(&params);
    let existing = profile::check(&directory, expected.as_deref())?;
    if params.uses_quhash() && existing {
        kaspa_consensus::consensus::factory::check_quhash_storage(
            &directory.join(META_DB),
            &directory.join(CONSENSUS_DB),
            &params,
            args.rocksdb_wal_dir.as_deref().map(std::path::Path::new),
        )
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    }
    Ok(())
}

fn validate_startup_or_exit(args: &Args) {
    if let Err(error) = validate_startup(args) {
        eprintln!("Node startup refused: {error}");
        exit(1);
    }
}

fn data_dir(args: &Args) -> PathBuf {
    get_app_dir_from_args(args).join(args.data_network_name()).join(DEFAULT_DATA_DIR)
}

fn request_database_deletion_approval(approve: bool) -> Result<bool, StartupRefused> {
    let msg = "Node database is from a different Kaspad *DB* version and needs to be fully deleted, do you confirm the delete? (y/n)";
    request_database_deletion_approval_with_message(msg, approve)
}

fn request_database_deletion_approval_with_message(message: &str, approve: bool) -> Result<bool, StartupRefused> {
    get_user_approval(message, approve)?;
    info!("Deleting databases due to incompatible Kaspad DB version");
    Ok(true) // Approval was granted; a rejection returns above, before anything is deleted.
}

/// A database written by a newer node cannot be opened or upgraded by this one. Returns the
/// deletion prompt for such a database, or `None` when this node can open or upgrade it.
fn newer_db_version_message(version: u32) -> Option<String> {
    (version > LATEST_DB_VERSION).then(|| {
        format!(
            "Node database is from a newer Kaspad DB version ({version}) than this node supports ({LATEST_DB_VERSION}). Downgrading requires deleting the database, do you confirm the delete? (y/n)"
        )
    })
}

/// Remove obsolete relation-store entries above level zero as part of the v5 -> v6
/// database migration. Kept separate so range boundaries and restart idempotence can
/// be regression-tested without starting the full daemon.
fn delete_v5_relation_ranges(consensus_db: &kaspa_database::prelude::DB, max_block_level: u8) {
    let start_level_bytes = 1u8.to_le_bytes();
    let end_level = max_block_level.checked_add(1).expect("maximum block level must leave an exclusive end level");
    let end_level_bytes = end_level.to_le_bytes();
    let mut writer = DirectDbWriter::new(consensus_db);

    for prefix in [DatabaseStorePrefixes::RelationsParents, DatabaseStorePrefixes::RelationsChildren] {
        let start: Vec<_> = prefix.into_iter().chain(start_level_bytes).collect();
        let end: Vec<_> = prefix.into_iter().chain(end_level_bytes).collect();
        writer.delete_range(start, end).unwrap();
    }
}

/// The operator declined an interactive startup confirmation, or it could not be read. The declined operation was not
/// performed; an earlier step that was confirmed separately (for example a DB version upgrade) may already be
/// persisted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupRefused(pub String);

impl std::fmt::Display for StartupRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StartupRefused {}

/// Asks for an interactive confirmation unless `approve` (`--yes`) is set. A rejection is returned, not turned into a
/// process exit here: the caller still holds open databases, and exiting with them open lets their destructors race
/// the process teardown (#111). [`create_core_with_runtime`] exits only after every handle has been dropped.
fn get_user_approval(message: &str, approve: bool) -> Result<(), StartupRefused> {
    if approve {
        return Ok(());
    }
    println!("{}", message);
    let mut input = String::new();
    match std::io::stdin().read_line(&mut input) {
        Ok(_) => {
            let lower = input.to_lowercase();
            let answer = lower.as_str().strip_suffix("\r\n").or(lower.as_str().strip_suffix('\n')).unwrap_or(lower.as_str());
            if answer == "y" || answer == "yes" {
                Ok(())
            } else {
                println!("Operation was rejected ({}), exiting..", answer);
                Err(StartupRefused(format!("operation was rejected ({answer})")))
            }
        }
        Err(error) => {
            println!("Error reading from console: {error}, exiting..");
            Err(StartupRefused(format!("error reading from console: {error}")))
        }
    }
}

/// Runtime configuration struct for the application.
#[derive(Default)]
pub struct Runtime {
    log_dir: Option<String>,
}

/// Get the application directory from the supplied [`Args`].
/// This function can be used to identify the location of
/// the application folder that contains kaspad logs and the database.
pub fn get_app_dir_from_args(args: &Args) -> PathBuf {
    let app_dir = args
        .appdir
        .clone()
        .unwrap_or_else(|| get_app_dir().as_path().to_str().unwrap().to_string())
        .replace('~', get_home_dir().as_path().to_str().unwrap());
    if app_dir.is_empty() { get_app_dir() } else { PathBuf::from(app_dir) }
}

/// Get the log directory from the supplied [`Args`].
pub fn get_log_dir(args: &Args) -> Option<String> {
    let app_dir = get_app_dir_from_args(args);

    // Logs directory is usually under the application directory, unless otherwise specified
    let log_dir = args.logdir.clone().unwrap_or_default().replace('~', get_home_dir().as_path().to_str().unwrap());
    let log_dir =
        if log_dir.is_empty() { app_dir.join(args.data_network_name()).join(DEFAULT_LOG_DIR) } else { PathBuf::from(log_dir) };

    if args.no_log_files { None } else { log_dir.to_str().map(String::from) }
}

impl Runtime {
    pub fn from_args(args: &Args) -> Self {
        validate_startup_or_exit(args);
        let log_dir = get_log_dir(args);

        // Initialize the logger
        cfg_if::cfg_if! {
            if #[cfg(feature = "semaphore-trace")] {
                kaspa_core::log::init_logger(log_dir.as_deref(), &format!("{},{}=debug", args.log_level, kaspa_utils::sync::semaphore_module_path()));
            } else {
                kaspa_core::log::init_logger(log_dir.as_deref(), &args.log_level);
            }
        };

        // Configure the panic behavior
        // As we log the panic, we want to set it up after the logger
        kaspa_core::panic::configure_panic();

        Self { log_dir: log_dir.map(|log_dir| log_dir.to_owned()) }
    }
}

/// Create [`Core`] instance with supplied [`Args`].
/// This function will automatically create a [`Runtime`]
/// instance with the supplied [`Args`] and then
/// call [`create_core_with_runtime`].
///
/// Usage semantics:
/// `let (core, rpc_core_service) = create_core(args);`
///
/// The instance of the [`RpcCoreService`] needs to be released
/// (dropped) before the `Core` is shut down.
///
pub fn create_core(args: Args, fd_total_budget: i32) -> (Arc<Core>, Arc<RpcCoreService>) {
    let rt = Runtime::from_args(&args);
    create_core_with_runtime(&rt, &args, fd_total_budget)
}

/// Configure RocksDB parameters from CLI arguments.
///
/// Returns: (preset, cache_budget, wal_directory)
fn configure_rocksdb(args: &Args) -> (RocksDbPreset, Option<usize>, Option<PathBuf>) {
    // Parse preset
    let preset = if let Some(preset_str) = &args.rocksdb_preset {
        match preset_str.parse::<RocksDbPreset>() {
            Ok(p) => {
                info!("Using RocksDB preset: {} - {}", p, p.description());
                info!("  Use case: {}", p.use_case());
                info!("  Memory requirements: {}", p.memory_requirements());
                p
            }
            Err(err) => {
                println!("Invalid RocksDB preset: {}", err);
                exit(1);
            }
        }
    } else {
        RocksDbPreset::Default
    };

    // Calculate cache budget for HDD preset
    let cache_budget = if matches!(preset, RocksDbPreset::Hdd) {
        if let Some(cache_mb) = args.rocksdb_cache_size {
            let cache_bytes = cache_mb * 1024 * 1024;
            info!("Custom RocksDB cache size: {} MB", cache_mb);
            Some(cache_bytes)
        } else {
            let base_cache = 256 * 1024 * 1024;
            let scaled_cache = (base_cache as f64 * args.ram_scale) as usize;
            let min_cache = 64 * 1024 * 1024;
            let final_cache = scaled_cache.max(min_cache);
            info!("RocksDB cache size: {} MB (scaled by ram-scale)", final_cache / 1024 / 1024);
            Some(final_cache)
        }
    } else {
        None
    };

    // Setup WAL directory if specified
    let wal_dir = args.rocksdb_wal_dir.as_ref().map(|custom_wal_dir| {
        let wal_path = PathBuf::from(custom_wal_dir);
        info!("Custom WAL directory: {}", wal_path.display());
        wal_path
    });

    (preset, cache_budget, wal_dir)
}

/// Create [`Core`] instance with supplied [`Args`] and [`Runtime`].
///
/// Usage semantics:
/// ```ignore
/// let Runtime = Runtime::from_args(&args); // or create your own
/// let (core, rpc_core_service) = create_core(&runtime, &args);
/// ```
///
/// The instance of the [`RpcCoreService`] needs to be released
/// (dropped) before the `Core` is shut down.
///
pub fn create_core_with_runtime(runtime: &Runtime, args: &Args, fd_total_budget: i32) -> (Arc<Core>, Arc<RpcCoreService>) {
    match try_create_core_with_runtime(runtime, args, fd_total_budget) {
        Ok(created) => created,
        // Every database handle opened by the constructor (meta DB, consensus DB, the stores holding clones of them)
        // was a local of `try_create_core_with_runtime` and is closed by now, so the exit no longer races their
        // destructors (#111).
        Err(StartupRefused(reason)) => {
            eprintln!("Node startup refused: {reason}");
            exit(1)
        }
    }
}

/// [`create_core_with_runtime`], but a declined startup confirmation is returned instead of ending the process. When
/// it returns `Err`, the declined operation was not performed and every database it opened has been closed. Steps
/// confirmed before the refusal (for example a DB version upgrade) are not rolled back.
pub fn try_create_core_with_runtime(
    runtime: &Runtime,
    args: &Args,
    fd_total_budget: i32,
) -> Result<(Arc<Core>, Arc<RpcCoreService>), StartupRefused> {
    validate_startup(args).map_err(|error| StartupRefused(error.to_string()))?;
    let normalized_args = args.with_profile_defaults();
    let args = &normalized_args;
    let network = args.network();
    let mut fd_remaining = fd_total_budget;
    let utxo_files_limit = if args.utxoindex {
        let utxo_files_limit = fd_remaining / 10;
        fd_remaining -= utxo_files_limit;
        utxo_files_limit
    } else {
        0
    };

    // Configure RocksDB parameters
    let (rocksdb_preset, cache_budget, wal_dir) = configure_rocksdb(args);

    let params = {
        let params: Params = args.pq_params().unwrap_or_else(|| network.into());
        match &args.override_params_file {
            Some(path) => {
                if network.is_mainnet() {
                    println!("Overriding params on mainnet is not allowed.");
                    exit(1);
                }

                let file_content = fs::read_to_string(path).unwrap_or_else(|err| {
                    println!("Failed to read override params file '{}': {}", path, err);
                    exit(1);
                });
                let override_params: OverrideParams = serde_json::from_str(&file_content).unwrap_or_else(|err| {
                    println!("Failed to parse override params file '{}': {}", path, err);
                    exit(1);
                });
                params.override_params(override_params)
            }
            None => params,
        }
    };

    let config = Arc::new(
        ConfigBuilder::new(params).adjust_perf_params_to_consensus_params().apply_args(|config| args.apply_to_config(config)).build(),
    );

    let app_dir = get_app_dir_from_args(args);
    let db_dir = data_dir(args);
    let payment_context = config.pq_payment_context().map_err(|error| StartupRefused(error.to_string()))?;
    let profile_identity = profile::identity(&config.params);

    // Print package name and version
    info!("{} v{}", env!("CARGO_PKG_NAME"), git::with_short_hash(version()));

    assert!(!db_dir.to_str().unwrap().is_empty());
    info!("Application directory: {}", app_dir.display());
    info!("Data directory: {}", db_dir.display());
    match runtime.log_dir.as_ref() {
        Some(s) => {
            info!("Logs directory: {}", s);
        }
        None => {
            info!("Logs to console only");
        }
    }

    let consensus_db_dir = db_dir.join(CONSENSUS_DB);
    let utxoindex_db_dir = db_dir.join(UTXOINDEX_DB);
    let meta_db_dir = db_dir.join(META_DB);

    let mut is_db_reset_needed = args.reset_db;

    // Reset Condition: User explicitly requested a reset
    if is_db_reset_needed && db_dir.exists() {
        let msg = "Reset DB was requested -- this means the current databases will be fully deleted,
do you confirm? (answer y/n or pass --yes to the Kaspad command line to confirm all interactive questions)";
        get_user_approval(msg, args.yes)?;
        info!("Deleting databases");
        fs::remove_dir_all(&db_dir).unwrap();
    }

    profile::initialize(&db_dir, profile_identity.as_deref()).map_err(|error| StartupRefused(error.to_string()))?;
    let create_db_directory = |path: &std::path::Path| {
        fs::create_dir_all(path).map_err(|error| StartupRefused(format!("cannot create {}: {error}", path.display())))
    };
    create_db_directory(&consensus_db_dir)?;
    create_db_directory(&meta_db_dir)?;
    if args.utxoindex {
        info!("Utxoindex Data directory {}", utxoindex_db_dir.display());
        create_db_directory(&utxoindex_db_dir)?;
    }

    if !args.archival
        && let Some(retention_period_days) = args.retention_period_days
    {
        // Look only at post-fork values (which are the worst-case)
        let finality_depth = config.finality_depth();
        let target_time_per_block = config.target_time_per_block(); // in ms

        let retention_period_milliseconds = (retention_period_days * 24.0 * 60.0 * 60.0 * 1000.0).ceil() as u64;
        if MINIMUM_RETENTION_PERIOD_DAYS <= retention_period_days {
            let total_blocks = retention_period_milliseconds / target_time_per_block;
            // This worst case usage only considers block space. It does not account for usage of
            // other stores (reachability, block status, mempool, etc.)
            let worst_case_usage =
                ((total_blocks + finality_depth) * (config.max_block_mass / TRANSIENT_BYTE_TO_MASS_FACTOR)) as f64 / ONE_GIGABYTE;

            info!(
                "Retention period is set to {} days. Disk usage may be up to {:.2} GB for block space required for this period.",
                retention_period_days, worst_case_usage
            );
        } else {
            panic!("Retention period ({}) must be at least {} days", retention_period_days, MINIMUM_RETENTION_PERIOD_DAYS);
        }
    }

    // DB used for addresses store and for multi-consensus management
    let mut meta_db = kaspa_database::prelude::ConnBuilder::default()
        .with_db_path(meta_db_dir.clone())
        .with_files_limit(META_DB_FILE_LIMIT)
        .with_preset(rocksdb_preset)
        .with_wal_dir(wal_dir.clone())
        .with_cache_budget(cache_budget)
        .try_build()
        .map_err(|error| StartupRefused(format!("meta DB open failed: {error}")))?;

    // Reset Condition: Need to reset DB if we can't find genesis in current DB
    if !config.uses_quhash() && !is_db_reset_needed && (args.testnet || args.devnet || args.simnet) {
        // Non-mainnet can be restarted, and when it does we need to reset the DB.
        // This will check if the current Genesis can be found the active consensus
        // DB (if one exists), and if not then ask to reset the DB.
        let active_consensus_dir_name = MultiConsensusManagementStore::try_new(meta_db.clone())
            .and_then(|store| store.active_consensus_dir_name())
            .map_err(|error| StartupRefused(format!("active consensus metadata: {error}")))?;

        match active_consensus_dir_name {
            Some(dir_name) => {
                let consensus_db = kaspa_database::prelude::ConnBuilder::default()
                    .with_db_path(consensus_db_dir.clone().join(dir_name))
                    .with_files_limit(1)
                    .with_preset(rocksdb_preset)
                    .with_wal_dir(wal_dir.clone())
                    .with_cache_budget(cache_budget)
                    .build_readonly()
                    .map_err(|error| StartupRefused(format!("active consensus genesis probe: {error}")))?;

                let headers_store = DbHeadersStore::new(consensus_db, CachePolicy::Empty, CachePolicy::Empty);

                if headers_store.has(config.genesis.hash).map_err(|error| StartupRefused(format!("genesis header lookup: {error}")))? {
                    debug!("Genesis is found in active consensus DB. No action needed.");
                } else {
                    let msg = "Genesis not found in active consensus DB. This happens when Testnets are restarted and your database needs to be fully deleted. Do you confirm the delete? (y/n)";
                    get_user_approval(msg, args.yes)?;

                    is_db_reset_needed = true;
                }
            }
            None => {
                debug!("Consensus not initialized yet. Skipping genesis check.");
            }
        }
    }

    // Reset Condition: Need to reset if we're upgrading from kaspad DB version
    // TEMP: upgrade from Alpha version or any version before this one
    'db_upgrade: while !config.uses_quhash()
        && !is_db_reset_needed
        && (meta_db.get_pinned(b"multi-consensus-metadata-key").is_ok_and(|r| r.is_some())
            || MultiConsensusManagementStore::new(meta_db.clone()).should_upgrade().unwrap())
    {
        let mut mcms = MultiConsensusManagementStore::new(meta_db.clone());
        let version = mcms.version().unwrap();

        if let Some(msg) = newer_db_version_message(version) {
            is_db_reset_needed = request_database_deletion_approval_with_message(&msg, args.yes)?;
            continue 'db_upgrade;
        }

        if version <= 3 {
            is_db_reset_needed = request_database_deletion_approval(args.yes)?;
            continue 'db_upgrade;
        }

        let msg = "NOTE: Node database is from an older version. Proceeding with the upgrade is instant and safe.
However, downgrading to an older node version later will require deleting the database.
Do you confirm? (y/n)";
        get_user_approval(msg, args.yes)?;
        if version <= 4 {
            mcms.set_version(5).unwrap();
        }
        if version <= 5 {
            let active_consensus_dir_name = mcms.active_consensus_dir_name().unwrap();

            match active_consensus_dir_name {
                Some(current_consensus_db) => {
                    // Apply soft upgrade logic: delete relation data from higher levels
                    // and then update DB version to 6

                    let consensus_db = kaspa_database::prelude::ConnBuilder::default()
                        .with_db_path(consensus_db_dir.clone().join(current_consensus_db))
                        .with_files_limit(10)
                        .with_preset(rocksdb_preset)
                        .with_wal_dir(wal_dir.clone())
                        .with_cache_budget(cache_budget)
                        .try_build()
                        .unwrap();

                    // If startup stops after the range deletes but before the version update,
                    // the next startup safely repeats this idempotent operation.
                    delete_v5_relation_ranges(&consensus_db, config.max_block_level);

                    //  update the version to one higher:
                    mcms.set_version(6).unwrap();
                    info!("Deprecated stores have been removed from database, storage will be gradually cleared in due time.");
                    info!("Database is now in version 6");
                }
                None => {
                    is_db_reset_needed = request_database_deletion_approval(args.yes)?;
                    continue 'db_upgrade;
                }
            }
        }
        // if we reached here, db should be upgraded fully and we should exit the loop next
        assert_eq!(mcms.version().unwrap(), LATEST_DB_VERSION);
    }

    // Will be true if any of the other condition above except args.reset_db
    // has set is_db_reset_needed to true
    if is_db_reset_needed && !args.reset_db {
        // Drop so that deletion works
        drop(meta_db);

        // Delete
        fs::remove_dir_all(db_dir.clone()).unwrap();

        // Recreate the empty folders
        profile::initialize(&db_dir, profile_identity.as_deref()).map_err(|error| StartupRefused(error.to_string()))?;
        create_db_directory(&consensus_db_dir)?;
        create_db_directory(&meta_db_dir)?;

        if args.utxoindex {
            create_db_directory(&utxoindex_db_dir)?;
        }

        // Reopen the DB
        meta_db = kaspa_database::prelude::ConnBuilder::default()
            .with_db_path(meta_db_dir)
            .with_files_limit(META_DB_FILE_LIMIT)
            .with_preset(rocksdb_preset)
            .with_wal_dir(wal_dir.clone())
            .with_cache_budget(cache_budget)
            .try_build()
            .map_err(|error| StartupRefused(format!("meta DB reopen failed: {error}")))?;
    }

    if !args.archival
        && MultiConsensusManagementStore::try_new(meta_db.clone())
            .and_then(|store| store.is_archival_node())
            .map_err(|error| StartupRefused(format!("archival metadata: {error}")))?
    {
        get_user_approval(
            "--archival is set to false although the node was previously archival. Proceeding may delete archived data. Do you confirm? (y/n)",
            args.yes,
        )?;
    }

    let connect_peers = args.connect_peers.iter().map(|x| x.normalize(config.default_p2p_port())).collect::<Vec<_>>();
    let add_peers = args.add_peers.iter().map(|x| x.normalize(config.default_p2p_port())).collect();
    let p2p_server_addr = args.listen.unwrap_or(ContextualNetAddress::unspecified()).normalize(config.default_p2p_port());
    // connect_peers means no DNS seeding and no outbound/inbound peers
    let outbound_target = if connect_peers.is_empty() { args.outbound_target } else { 0 };
    let inbound_limit = if connect_peers.is_empty() { args.inbound_limit } else { 0 };
    let dns_seeders = if connect_peers.is_empty() && !args.disable_dns_seeding { config.dns_seeders } else { &[] };

    let grpc_server_addr = args.rpclisten.unwrap_or(ContextualNetAddress::loopback()).normalize(config.default_rpc_port());

    let core = Arc::new(Core::new());

    // ---

    let tick_service = Arc::new(TickService::new());
    let (notification_send, notification_recv) = unbounded();
    let max_tracked_addresses = if args.utxoindex && args.max_tracked_addresses > 0 { Some(args.max_tracked_addresses) } else { None };
    let subscription_context = SubscriptionContext::with_options(max_tracked_addresses);
    let notification_root = Arc::new(ConsensusNotificationRoot::with_context(notification_send, subscription_context.clone()));
    let processing_counters = Arc::new(ProcessingCounters::default());
    let mining_counters = Arc::new(MiningCounters::default());
    let wrpc_borsh_counters = Arc::new(WrpcServerCounters::default());
    let wrpc_json_counters = Arc::new(WrpcServerCounters::default());
    let tx_script_cache_counters = Arc::new(TxScriptCacheCounters::default());
    let p2p_tower_counters = Arc::new(TowerConnectionCounters::default());
    let grpc_tower_counters = Arc::new(TowerConnectionCounters::default());

    // Use `num_cpus` background threads for the consensus database as recommended by rocksdb
    let mining_rules = Arc::new(MiningRules::default());
    let consensus_db_parallelism = num_cpus::get();
    let consensus_factory = ConsensusFactory::try_new(
        meta_db.clone(),
        &config,
        consensus_db_dir,
        consensus_db_parallelism,
        notification_root.clone(),
        processing_counters.clone(),
        tx_script_cache_counters.clone(),
        fd_remaining,
        mining_rules.clone(),
        rocksdb_preset,
        wal_dir.clone(),
        cache_budget,
    )
    .map_err(StartupRefused)?;
    let consensus_manager = Arc::new(ConsensusManager::try_new(Arc::new(consensus_factory)).map_err(StartupRefused)?);
    let consensus_monitor = Arc::new(ConsensusMonitor::new(processing_counters.clone(), tick_service.clone()));

    let perf_monitor_builder = PerfMonitorBuilder::new()
        .with_fetch_interval(Duration::from_secs(args.perf_metrics_interval_sec))
        .with_tick_service(tick_service.clone());
    let perf_monitor = if args.perf_metrics {
        let cb = move |counters: CountersSnapshot| {
            debug!("[{}] {}", kaspa_perf_monitor::SERVICE_NAME, counters.to_process_metrics_display());
            debug!("[{}] {}", kaspa_perf_monitor::SERVICE_NAME, counters.to_io_metrics_display());
            #[cfg(feature = "heap")]
            debug!("[{}] heap stats: {:?}", kaspa_perf_monitor::SERVICE_NAME, dhat::HeapStats::get());
        };
        Arc::new(perf_monitor_builder.with_fetch_cb(cb).build())
    } else {
        Arc::new(perf_monitor_builder.build())
    };

    let system_info = SystemInfo::new(git::hash(), git::short_hash(), git::version());

    let notify_service = Arc::new(NotifyService::new(notification_root.clone(), notification_recv, subscription_context.clone()));
    let index_service: Option<Arc<IndexService>> = if args.utxoindex {
        // Use only a single thread for none-consensus databases
        let desired_files_limit = utxo_files_limit.max(1);
        let build_db = |files_limit: i32| {
            kaspa_database::prelude::ConnBuilder::default()
                .with_db_path(utxoindex_db_dir.clone())
                .with_files_limit(files_limit)
                .with_preset(rocksdb_preset)
                .with_wal_dir(wal_dir.clone())
                .with_cache_budget(cache_budget)
                .try_build()
        };
        let utxoindex_db = match build_db(desired_files_limit) {
            Ok(db) => db,
            Err(DbOpenError::FdBudget(err)) => {
                let remainder = (err.limit - err.acquired).max(1);
                let fallback_files_limit = desired_files_limit.min((remainder / 2).max(1));
                warn!(
                    "Failed to acquire FD budget for utxoindex DB (desired_files_limit={}, acquired={}, limit={}), retrying with files_limit={}",
                    desired_files_limit, err.acquired, err.limit, fallback_files_limit
                );
                build_db(fallback_files_limit).map_err(|error| StartupRefused(format!("utxoindex DB retry failed: {error}")))?
            }
            Err(error) => return Err(StartupRefused(format!("utxoindex DB open failed: {error}"))),
        };
        let utxoindex = UtxoIndexProxy::new(UtxoIndex::new(consensus_manager.clone(), utxoindex_db).unwrap());
        let index_service = Arc::new(IndexService::new(&notify_service.notifier(), subscription_context.clone(), Some(utxoindex)));
        Some(index_service)
    } else {
        None
    };

    let (address_manager, port_mapping_extender_svc) = AddressManager::new(config.clone(), meta_db, tick_service.clone());

    let mining_manager = MiningManagerProxy::new(Arc::new(MiningManager::new_with_payment_context_and_stealth_policy(
        config.target_time_per_block(),
        false,
        config.max_block_mass,
        config.ram_scale,
        payment_context,
        args.disable_stealth_policy_for_tests,
        config.block_template_cache_lifetime,
        mining_counters.clone(),
    )));
    let mining_monitor =
        Arc::new(MiningMonitor::new(mining_manager.clone(), mining_counters, tx_script_cache_counters.clone(), tick_service.clone()));

    let hub = Hub::new();
    let mining_rule_engine = Arc::new(MiningRuleEngine::new(
        consensus_manager.clone(),
        config.clone(),
        processing_counters.clone(),
        tick_service.clone(),
        hub.clone(),
        mining_rules,
    ));
    let flow_context = Arc::new(FlowContext::new(
        consensus_manager.clone(),
        address_manager,
        config.clone(),
        mining_manager.clone(),
        tick_service.clone(),
        notification_root,
        hub.clone(),
        mining_rule_engine.clone(),
    ));
    let p2p_service = Arc::new(P2pService::new(
        flow_context.clone(),
        connect_peers,
        add_peers,
        p2p_server_addr,
        outbound_target,
        inbound_limit,
        dns_seeders,
        config.default_p2p_port(),
        p2p_tower_counters.clone(),
    ));

    let anchor_hint_cache = index_service.as_ref().map(|x| x.stealth_anchor_cache());

    let rpc_core_service = Arc::new(RpcCoreService::new(
        consensus_manager.clone(),
        notify_service.notifier(),
        index_service.as_ref().map(|x| x.notifier()),
        mining_manager,
        flow_context,
        subscription_context,
        index_service.as_ref().map(|x| x.utxoindex().unwrap()),
        config.clone(),
        core.clone(),
        processing_counters,
        wrpc_borsh_counters.clone(),
        wrpc_json_counters.clone(),
        perf_monitor.clone(),
        p2p_tower_counters.clone(),
        grpc_tower_counters.clone(),
        system_info,
        mining_rule_engine.clone(),
        anchor_hint_cache,
    ));
    let grpc_service_broadcasters: usize = 3; // TODO: add a command line argument or derive from other arg/config/host-related fields
    let grpc_service = if !args.disable_grpc {
        Some(Arc::new(GrpcService::new(
            grpc_server_addr,
            config,
            rpc_core_service.clone(),
            args.rpc_max_clients,
            grpc_service_broadcasters,
            grpc_tower_counters,
        )))
    } else {
        None
    };

    // Create an async runtime and register the top-level async services
    let async_runtime = Arc::new(AsyncRuntime::new(args.async_threads));
    async_runtime.register(tick_service);
    async_runtime.register(notify_service);
    if let Some(index_service) = index_service {
        async_runtime.register(index_service)
    };
    if let Some(port_mapping_extender_svc) = port_mapping_extender_svc {
        async_runtime.register(Arc::new(port_mapping_extender_svc))
    };
    async_runtime.register(rpc_core_service.clone());
    if let Some(grpc_service) = grpc_service {
        async_runtime.register(grpc_service)
    }
    async_runtime.register(p2p_service);
    async_runtime.register(consensus_monitor);
    async_runtime.register(mining_monitor);
    async_runtime.register(perf_monitor);
    async_runtime.register(mining_rule_engine);

    let wrpc_service_tasks: usize = 2; // num_cpus::get() / 2;
    // Register wRPC servers based on command line arguments
    [
        (args.rpclisten_borsh.clone(), WrpcEncoding::Borsh, wrpc_borsh_counters),
        (args.rpclisten_json.clone(), WrpcEncoding::SerdeJson, wrpc_json_counters),
    ]
    .into_iter()
    .filter_map(|(listen_address, encoding, wrpc_server_counters)| {
        listen_address.map(|listen_address| {
            Arc::new(WrpcService::new(
                wrpc_service_tasks,
                Some(rpc_core_service.clone()),
                &encoding,
                wrpc_server_counters,
                WrpcServerOptions {
                    listen_address: listen_address.to_address(&network.network_type, &encoding).to_string(), // TODO: use a normalized ContextualNetAddress instead of a String
                    verbose: args.wrpc_verbose,
                    ..WrpcServerOptions::default()
                },
            ))
        })
    })
    .for_each(|server| async_runtime.register(server));

    // Consensus must start first in order to init genesis in stores
    core.bind(consensus_manager);
    core.bind(async_runtime);

    Ok((core, rpc_core_service))
}

#[cfg(test)]
mod db_version_tests {
    use super::*;

    /// Upstream 6dea2bd7: a newer DB version is refused (deletion prompt) instead of being shown the
    /// older-version upgrade prompt and then tripping the version assert.
    #[test]
    fn newer_db_version_is_refused_and_older_versions_are_not() {
        let msg = newer_db_version_message(LATEST_DB_VERSION + 1).expect("newer DB must be refused");
        assert!(msg.contains(&format!("({})", LATEST_DB_VERSION + 1)) && msg.contains(&format!("({LATEST_DB_VERSION})")));
        assert!(newer_db_version_message(LATEST_DB_VERSION).is_none());
        assert!(newer_db_version_message(LATEST_DB_VERSION - 1).is_none());
        assert!(newer_db_version_message(0).is_none());
    }

    /// Simulate a process stopping after the v5 range deletes but before the metadata
    /// version is advanced. Reopening and repeating the migration must be safe.
    #[test]
    fn v5_relation_cleanup_is_idempotent_after_interrupted_version_update() {
        let temp = tempfile::tempdir().unwrap();
        let meta_path = temp.path().join("meta");
        let consensus_path = temp.path().join("consensus");
        let max_block_level = 3u8;
        let end_level = max_block_level.checked_add(1).expect("fixture maximum level must leave an exclusive end level");

        let meta_db =
            kaspa_database::prelude::ConnBuilder::default().with_db_path(meta_path.clone()).with_files_limit(5).build().unwrap();
        let mut metadata = MultiConsensusManagementStore::new(meta_db.clone());
        metadata.set_version(5).unwrap();
        drop(metadata);
        drop(meta_db);

        let consensus_db =
            kaspa_database::prelude::ConnBuilder::default().with_db_path(consensus_path.clone()).with_files_limit(10).build().unwrap();
        let mut writer = DirectDbWriter::new(&consensus_db);
        for prefix in [DatabaseStorePrefixes::RelationsParents, DatabaseStorePrefixes::RelationsChildren] {
            for level in [0, 1, max_block_level, end_level] {
                writer.put(vec![prefix as u8, level, 0], b"legacy relation").unwrap();
            }
        }
        let proof_key = vec![DatabaseStorePrefixes::PruningProofDescriptor as u8, 0, 0];
        writer.put(proof_key.clone(), b"preserved proof metadata").unwrap();
        drop(writer);

        // First startup deletes the obsolete ranges, then the process crashes before
        // set_version(6). The metadata must still report v5.
        delete_v5_relation_ranges(&consensus_db, max_block_level);
        drop(consensus_db);
        let meta_db =
            kaspa_database::prelude::ConnBuilder::default().with_db_path(meta_path.clone()).with_files_limit(5).build().unwrap();
        let metadata = MultiConsensusManagementStore::new(meta_db.clone());
        assert_eq!(metadata.version().unwrap(), 5);
        drop(metadata);
        drop(meta_db);

        // Restart repeats the exact operation and is idempotent.
        let consensus_db =
            kaspa_database::prelude::ConnBuilder::default().with_db_path(consensus_path.clone()).with_files_limit(10).build().unwrap();
        delete_v5_relation_ranges(&consensus_db, max_block_level);
        for prefix in [DatabaseStorePrefixes::RelationsParents, DatabaseStorePrefixes::RelationsChildren] {
            assert!(consensus_db.get_pinned(vec![prefix as u8, 0, 0]).unwrap().is_some());
            assert!(consensus_db.get_pinned(vec![prefix as u8, 1, 0]).unwrap().is_none());
            assert!(consensus_db.get_pinned(vec![prefix as u8, max_block_level, 0]).unwrap().is_none());
            assert!(consensus_db.get_pinned(vec![prefix as u8, end_level, 0]).unwrap().is_some());
        }
        assert!(consensus_db.get_pinned(proof_key).unwrap().is_some());
        drop(consensus_db);

        let meta_db =
            kaspa_database::prelude::ConnBuilder::default().with_db_path(meta_path.clone()).with_files_limit(5).build().unwrap();
        let mut metadata = MultiConsensusManagementStore::new(meta_db.clone());
        metadata.set_version(6).unwrap();
        drop(metadata);
        drop(meta_db);

        let meta_db = kaspa_database::prelude::ConnBuilder::default().with_db_path(meta_path).with_files_limit(5).build().unwrap();
        assert_eq!(MultiConsensusManagementStore::new(meta_db).version().unwrap(), 6);
    }
}

#[cfg(test)]
mod pq_startup_tests {
    use super::*;

    #[test]
    fn pq_testnet3_damaged_storage_refuses_programmatic_open_before_logging() {
        let temp = tempfile::tempdir().unwrap();
        let args = Args { pq_testnet_3: true, appdir: Some(temp.path().to_str().unwrap().into()), yes: true, ..Default::default() };
        let directory = data_dir(&args);
        let expected = profile::identity(&args.pq_params().unwrap()).unwrap();
        profile::initialize(&directory, Some(&expected)).unwrap();
        fs::write(directory.join("keep"), b"previous interrupted start").unwrap();
        for reset_db in [false, true] {
            let attempt = Args { reset_db, ..args.clone() };
            let failure = match try_create_core_with_runtime(&Runtime::default(), &attempt, 128) {
                Ok(_) => panic!("unrecoverable storage was opened"),
                Err(error) => error,
            };
            let reason = if reset_db { "database reset" } else { "QuHash metadata" };
            assert!(failure.0.contains(reason), "{failure}");
            assert_eq!(fs::read(directory.join("pq-profile")).unwrap(), expected.as_bytes());
            assert_eq!(fs::read(directory.join("keep")).unwrap(), b"previous interrupted start");
            assert_eq!(fs::read_dir(&directory).unwrap().count(), 2);
            assert!(!directory.parent().unwrap().join(DEFAULT_LOG_DIR).exists());
        }
    }

    #[test]
    fn yes_and_reset_never_bypass_wrong_profile_preflight() {
        let temp = tempfile::tempdir().unwrap();
        let mut args = Args { pq_devnet: true, appdir: Some(temp.path().to_str().unwrap().into()), ..Default::default() };
        let directory = data_dir(&args);
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("existing-data"), b"preserve me").unwrap();
        let params = kaspa_consensus_core::config::params::pq_devnet_params();
        let old_contract = format!(
            "chain-id={}\ngenesis-hash={}\npayment-version=1\n",
            kaspa_hashes::Hash::from_bytes(params.pq_chain_id.unwrap()),
            params.genesis.hash
        );
        for marker in ["wrong immutable identity", old_contract.as_str()] {
            fs::write(directory.join("pq-profile"), marker).unwrap();
            for (yes, reset_db) in [(false, false), (true, false), (false, true), (true, true)] {
                args.yes = yes;
                args.reset_db = reset_db;
                assert!(validate_startup(&args).is_err());
                assert_eq!(fs::read(directory.join("pq-profile")).unwrap(), marker.as_bytes());
                assert_eq!(fs::read(directory.join("existing-data")).unwrap(), b"preserve me");
                assert_eq!(fs::read_dir(&directory).unwrap().count(), 2);
                assert!(!directory.parent().unwrap().join(DEFAULT_LOG_DIR).exists());
            }
        }
    }

    #[test]
    fn external_consensus_override_is_rejected_before_creating_any_profile_directory() {
        let temp = tempfile::tempdir().unwrap();
        let appdir = temp.path().join("unused");
        let args = Args {
            pq_devnet: true,
            appdir: Some(appdir.to_str().unwrap().into()),
            override_params_file: Some("not-read.toml".into()),
            ..Default::default()
        };
        let error = validate_startup(&args).unwrap_err();
        assert!(error.to_string().contains("override-params-file"));
        assert!(!appdir.exists());
    }

    #[test]
    fn public_endpoint_is_rejected_before_creating_any_profile_directory() {
        let temp = tempfile::tempdir().unwrap();
        let appdir = temp.path().join("unused");
        let args = Args {
            pq_devnet: true,
            appdir: Some(appdir.to_str().unwrap().into()),
            listen: Some("0.0.0.0:16111".parse().unwrap()),
            ..Default::default()
        };
        let error = validate_startup(&args).unwrap_err();
        assert!(error.to_string().contains("loopback"));
        assert!(!appdir.exists());
    }
}
