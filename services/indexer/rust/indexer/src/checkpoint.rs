// Qaspa: upstream's checkpoint thread (a raw `block_checkpoint` saved apart from the rows it covers, cleared and
// retried after shutdown; review X1/X2) is removed. Raw progress is written by the raw unit itself (I2.3); these
// types stay for the upstream acceptance metrics until I3.
use simply_kaspa_database::models::types::hash::Hash as SqlHash;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CheckpointOrigin {
    Blocks,
    Transactions,
    Vcp,
    Initial, // Only set at startup, not used for checkpoint processing
}

#[derive(Clone)]
pub struct CheckpointBlock {
    pub origin: CheckpointOrigin,
    pub hash: SqlHash,
    pub timestamp: u64,
    pub daa_score: u64,
    pub blue_score: u64,
}
