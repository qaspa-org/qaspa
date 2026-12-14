use clap::builder::TypedValueParser;
use clap::error::{Error, ErrorKind};
use clap::{Args, Parser, ValueEnum};
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::time::Duration;
use utoipa::ToSchema;

#[derive(Clone, Debug, PartialEq, Eq, ValueEnum, ToSchema, Serialize, Deserialize)]
#[clap(rename_all = "snake_case")]
pub enum CliEnable {
    None,
    /// NO-OP - inputs are always resolved
    TransactionsInputsResolve,
}

#[derive(Clone, Debug, PartialEq, Eq, ValueEnum, ToSchema, Serialize, Deserialize)]
#[clap(rename_all = "snake_case")]
pub enum CliDisable {
    None,
    /// Disables the virtual chain processor / the transactions_acceptances table
    VirtualChainProcessing,
    /// Disables transaction acceptance, marks chain blocks as long as VCP is not disabled
    TransactionAcceptance,
    /// Disables transaction processing / all transaction related tables
    TransactionProcessing,
    /// Disables the blocks table
    BlocksTable,
    /// Disables the block_parent table
    BlockParentTable,
    /// Disables the transactions table
    TransactionsTable,
    /// Disables transactions inputs (array column)
    TransactionsInputs,
    /// Disables transactions outputs (array column)
    TransactionsOutputs,
    /// Disables the addresses_transactions (or scripts_transactions) table
    AddressesTransactionsTable,
    /// Ignores all rejected transactions (improves performance)
    RejectedTransactions,
    /// Ignores rejected non-coinbase transactions (improves performance)
    RejectedNonCbTransactions,
}

#[derive(Clone, Debug, PartialEq, Eq, ValueEnum, ToSchema, Serialize, Deserialize)]
#[clap(rename_all = "snake_case")]
pub enum CliField {
    None,
    BlockAcceptedIdMerkleRoot,
    BlockTransactionIds,
    BlockMergeSetBluesHashes,
    BlockMergeSetRedsHashes,
    BlockSelectedParentHash,
    BlockBits,
    BlockBlueWork,
    /// Used for sorting blocks
    BlockBlueScore,
    BlockDaaScore,
    BlockHashMerkleRoot,
    BlockNonce,
    BlockPruningPoint,
    BlockTimestamp,
    BlockUtxoCommitment,
    BlockVersion,
    /// Used for identifying tx type (coinbase/regular)
    TxSubnetworkId,
    TxHash,
    TxMass,
    TxPayload,
    /// Used for sorting transactions
    TxBlockTime,
    /// Used for identifying wallet address of sender
    TxInPreviousOutpoint,
    TxInSignatureScript,
    /// Used for v0 transactions
    TxInSigOpCount,
    /// Used for v>=1 transactions
    TxInComputeBudget,
    /// The spent UTXOs covenant_id if any
    TxInCovenantId,
    TxOutAmount,
    /// Excluding both this and script_public_key_address will disable adress-/scripts_transactions
    TxOutScriptPublicKey,
    /// Excluding this, scripts_transactions to be populated instead of adresses_transactions
    TxOutScriptPublicKeyAddress,
    TxBlockHash,
    TxOutCovenantAuthorizingInput,
    TxOutCovenantId,
}

#[derive(Parser, Clone, Debug, ToSchema, Serialize, Deserialize)]
#[command(name = "simply-kaspa-indexer", version = env!("VERGEN_GIT_DESCRIBE"))]
#[serde(rename_all = "camelCase")]
// Qaspa: the node endpoints, database and chain come from the installed environment (settings.rs), never from
// arguments or defaults. Upstream modes outside the product contract are `skip`: not command-line options at all,
// so passing one is refused before anything runs (DDL, pruning, checkpoint override, filtering, web listener).
pub struct CliArgs {
    #[clap(skip)]
    pub listen: String,
    #[clap(skip)]
    pub base_path: String,
    #[clap(long, default_value = "info", help = "error, warn, info, debug, trace, off")]
    pub log_level: String,
    #[clap(long, help = "Disable colored output")]
    pub log_no_color: bool,
    #[clap(short, long, default_value = "1.0", help = "Batch size factor [0.1-10]. Adjusts internal queues and database batch sizes")]
    pub batch_scale: f64,
    #[clap(long, default_value = "2", help = "Batch concurrency factor [1-10]. Per table batch concurrency")]
    pub batch_concurrency: i8,
    #[clap(short = 't', long, default_value = "60", help = "Cache ttl (secs). Adjusts tx/block caches for in-memory de-duplication")]
    pub cache_ttl: u64,
    #[clap(long, default_value = "1000", value_parser = clap::value_parser!(u64).range(100..=10000), help = "Poll interval for blocks (ms)")]
    pub block_interval: u64,
    #[clap(long, default_value = "1000", value_parser = clap::value_parser!(u64).range(100..=10000), help = "Poll interval for vcp (ms)")]
    pub vcp_interval: u64,
    #[clap(long, default_value = "600", value_parser = clap::value_parser!(u64).range(10..=86400), help = "Window size for automatic vcp tip distance adjustment (in seconds)")]
    pub vcp_window: u64,
    #[clap(skip)]
    pub ignore_checkpoint: Option<String>,
    #[clap(skip)]
    pub upgrade_db: bool,
    #[clap(skip)]
    pub initialize_db: bool,
    #[clap(skip)]
    pub pruning: PruningConfig,
    #[clap(skip)]
    pub enable: Option<Vec<CliEnable>>,
    #[clap(skip)]
    pub disable: Option<Vec<CliDisable>>,
    #[clap(skip)]
    pub exclude_fields: Option<Vec<CliField>>,
    #[clap(skip)]
    pub ignore_self_sends: Option<Vec<String>>,
}

impl CliArgs {
    pub fn is_enabled(&self, feature: CliEnable) -> bool {
        self.enable.as_ref().is_some_and(|enable| enable.contains(&feature))
    }

    pub fn is_disabled(&self, feature: CliDisable) -> bool {
        self.disable.as_ref().is_some_and(|disable| disable.contains(&feature))
    }

    pub fn is_excluded(&self, field: CliField) -> bool {
        if let Some(exclude_fields) = self.exclude_fields.clone() { exclude_fields.contains(&field) } else { false }
    }

    pub fn version(&self) -> String {
        env!("VERGEN_GIT_DESCRIBE").to_string()
    }

    pub fn commit_id(&self) -> String {
        env!("VERGEN_GIT_SHA").to_string()
    }
}

#[derive(Debug, Clone, Default, Args, ToSchema, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PruningConfig {
    #[clap(long, default_missing_value = "0 * * * *", num_args = 0..=1, help = "Enables db pruning. Optional cron expression (UTC). Default: '0 * * * *' = hourly")]
    pub prune_db: Option<String>,
    #[clap(long, default_value = "100000", help = "Batch size for db pruning")]
    pub prune_batch_size: i32,
    #[clap(long, value_parser = HumantimeDurationParser, help = "Global data retention for db pruning. Ex: 60d, 24h, etc")]
    #[serde(with = "humantime_serde")]
    pub retention: Option<Duration>,
    #[clap(long, value_parser = HumantimeDurationParser, help = "Retention for block_parent table")]
    #[serde(with = "humantime_serde")]
    pub retention_block_parent: Option<Duration>,
    #[clap(long, value_parser = HumantimeDurationParser, help = "Retention for blocks table")]
    #[serde(with = "humantime_serde")]
    pub retention_blocks: Option<Duration>,
    #[clap(long, value_parser = HumantimeDurationParser, help = "Retention for transactions_* tables")]
    #[serde(with = "humantime_serde")]
    pub retention_transactions: Option<Duration>,
    #[clap(long, value_parser = HumantimeDurationParser, help = "Retention for transactions_acceptances table")]
    #[serde(with = "humantime_serde")]
    pub retention_transactions_acceptances: Option<Duration>,
    #[clap(long, value_parser = HumantimeDurationParser, help = "Retention for addresses_transactions, scripts_transactions tables")]
    #[serde(with = "humantime_serde")]
    pub retention_addresses_transactions: Option<Duration>,
}

impl PruningConfig {
    pub fn resolve(&self, specific: Option<Duration>) -> Option<Duration> {
        specific.or(self.retention)
    }

    pub fn resolved(mut self) -> Self {
        self.retention_block_parent = self.resolve(self.retention_block_parent);
        self.retention_blocks = self.resolve(self.retention_blocks);
        self.retention_transactions = self.resolve(self.retention_transactions);
        self.retention_transactions_acceptances = self.resolve(self.retention_transactions_acceptances);
        self.retention_addresses_transactions = self.resolve(self.retention_addresses_transactions);
        self
    }
}

#[derive(Clone)]
pub struct HumantimeDurationParser;

impl TypedValueParser for HumantimeDurationParser {
    type Value = Duration;

    fn parse_ref(&self, _cmd: &clap::Command, _arg: Option<&clap::Arg>, raw: &OsStr) -> Result<Self::Value, clap::Error> {
        let input = raw.to_string_lossy();
        humantime::parse_duration(&input)
            .map_err(|err| Error::raw(ErrorKind::ValueValidation, format!("Invalid duration '{}': {}", input, err)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_modes_outside_the_contract_are_refused_before_start() {
        // F01/F03, U09/U10/U12/U13: each of these parsed (and some ran DDL, pruning or a listener) upstream
        for refused in [
            &["--rpc-url", "ws://127.0.0.1:17110"][..],
            &["--network", "mainnet"],
            &["--database-url", "postgres://u:p@h/db"],
            &["--listen", "0.0.0.0:8500"],
            &["--base-path", "/x"],
            &["--initialize-db"],
            &["-c"],
            &["--upgrade-db"],
            &["-u"],
            &["--ignore-checkpoint", "p"],
            &["--prune-db"],
            &["--retention", "1d"],
            &["--prune-batch-size", "0"],
            &["--enable", "transactions_inputs_resolve"],
            &["--disable", "transaction_processing"],
            &["--exclude-fields", "tx_payload"],
            &["--ignore-self-sends", "a,b"],
        ] {
            let args = [&["simply-kaspa-indexer"][..], refused].concat();
            let err = CliArgs::try_parse_from(args).expect_err(&format!("{refused:?} must be refused"));
            assert_eq!(err.kind(), ErrorKind::UnknownArgument, "{refused:?}");
        }
        let args = CliArgs::try_parse_from(["simply-kaspa-indexer", "--log-level", "debug", "--batch-scale", "2"]).unwrap();
        assert!(!args.initialize_db && !args.upgrade_db && args.ignore_checkpoint.is_none() && args.pruning.prune_db.is_none());
        assert!(args.disable.is_none() && args.exclude_fields.is_none() && args.ignore_self_sends.is_none() && args.listen.is_empty());
    }
}
