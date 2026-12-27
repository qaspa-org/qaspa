use crate::BlockLevel;

use super::{block::RuleError, tx::TxRuleError};
use kaspa_hashes::Hash;
use thiserror::Error;

#[derive(Error, Debug, Clone)]
pub enum PruningImportError {
    #[error("invalid QuHash snapshot: {0}")]
    InvalidQuHash(&'static str),

    #[error("expected pruning point {expected}, got {actual}")]
    UnexpectedPruningPoint { expected: Hash, actual: Hash },
    #[error("could not set up temporary pruning proof storage: {0}")]
    TemporaryProofStorage(String),

    #[error("pruning proof doesn't have {0} levels")]
    ProofNotEnoughLevels(usize),

    #[error("block {0} level is {1} when it's expected to be at least {2}")]
    PruningProofWrongBlockLevel(Hash, BlockLevel, BlockLevel),

    #[error("the proof header {0} is missing known parents at level {1}")]
    PruningProofHeaderWithNoKnownParents(Hash, BlockLevel),

    #[error("the pruning proof header {0} has no parents and is not the configured genesis")]
    PruningProofUnexpectedParentlessHeader(Hash),

    #[error("the pruning proof header {0} declares unsupported difficulty bits {1:#010x}")]
    PruningProofInvalidDifficulty(Hash, u32),

    #[error("GHOSTDAG work for pruning proof header {0} at level {1} cannot be represented")]
    PruningProofInvalidGhostdagWork(Hash, BlockLevel),

    #[error("the proof header {0} at level {1} has blue work inconsistent with its parents")]
    PruningProofInconsistentBlueWork(Hash, BlockLevel),

    #[error("proof level {0} is missing the block at depth m in level {1}")]
    PruningProofMissingBlockAtDepthMFromNextLevel(BlockLevel, BlockLevel),

    #[error("the selected tip {0} at level {1} is not a parent of the pruning point")]
    PruningProofMissesBlocksBelowPruningPoint(Hash, BlockLevel),

    #[error("the pruning proof selected tip {0} at level {1} is not the pruning point")]
    PruningProofSelectedTipIsNotThePruningPoint(Hash, BlockLevel),

    #[error("the pruning proof selected tip {0} at level {1} is not a parent of the pruning point on the same level")]
    PruningProofSelectedTipNotParentOfPruningPoint(Hash, BlockLevel),

    #[error("the pruning proof selected tip {0} at level {1} blue score {2} < 2M and root is not genesis")]
    PruningProofSelectedTipNotEnoughBlueScore(Hash, BlockLevel, u64),

    #[error("the pruning proof last header {0} at level {2} is not the computed selected tip {1}")]
    PruningProofSelectedTipNotLast(Hash, Hash, BlockLevel),

    #[error("provided pruning proof is weaker than local: {0}")]
    ProofWeaknessError(#[from] ProofWeakness),

    #[error("the pruning proof is missing headers")]
    PruningProofNotEnoughHeaders,

    #[error("block {0} already appeared in the proof headers for level {1}")]
    PruningProofDuplicateHeaderAtLevel(Hash, BlockLevel),

    #[error("trusted block {0} is in the anticone of the pruning point but does not have block body")]
    PruningPointAnticoneMissingBody(Hash),

    #[error("new pruning point has an invalid transaction {0}: {1}")]
    NewPruningPointTxError(Hash, TxRuleError),

    #[error("new pruning point has some invalid transactions")]
    NewPruningPointTxErrors,

    #[error("new pruning point transaction {0} is missing a UTXO entry")]
    NewPruningPointTxMissingUTXOEntry(Hash),

    #[error("the imported multiset hash was expected to be {0} and was actually {1}")]
    ImportedMultisetHashMismatch(Hash, Hash),

    #[error("the persisted pruning-point UTXO multiset was expected to be {0} and was actually {1}")]
    PersistedMultisetHashMismatch(Hash, Hash),

    #[error("duplicate outpoint {0} in pruning-point UTXO import")]
    DuplicateUtxoOutpoint(String),

    #[error("failed to access pruning-point UTXO store during import: {0}")]
    UtxoSetImportError(String),

    #[error("pruning import data lead to validation rule error")]
    PruningImportRuleError(#[from] RuleError),

    #[error("process exit was initiated while validating pruning point proof")]
    PruningValidationInterrupted,

    #[error("block {0} at level {1} has invalid proof of work for level")]
    ProofOfWorkFailed(Hash, BlockLevel),

    #[error("past pruning points at indices {0}, {1} have non monotonic blue score {2}, {3}")]
    InconsistentPastPruningPoints(usize, usize, u64, u64),

    #[error("past pruning points contains {0} duplications")]
    DuplicatedPastPruningPoints(usize),

    #[error("pruning point {0} of header {1} is not consistent with past pruning points")]
    WrongHeaderPruningPoint(Hash, Hash),

    #[error("a past pruning point is pointing at a missing point")]
    MissingPointedPruningPoint,

    #[error("a past pruning point is pointing at the wrong point")]
    WrongPointedPruningPoint,

    #[error("a past pruning point has not been pointed at")]
    UnpointedPruningPoint,

    #[error("got trusted block {0} in the future of the pruning point {1}")]
    TrustedBlockInPruningPointFuture(Hash, Hash),

    #[error("trusted block {0} has invalid selected parent {1}")]
    InvalidTrustedSelectedParent(Hash, Hash),

    #[error("pruning proof header {0} does not have strictly greater blue work than retained parent {1}")]
    InvalidPruningProofParentOrder(Hash, Hash),

    #[error("failed to reconstruct reachability for pruning proof header {0}: {1}")]
    PruningProofReachability(Hash, String),

    #[error("trusted block {0} has GHOSTDAG blue work that does not match its header")]
    TrustedBlockBlueWorkMismatch(Hash),
}

impl From<std::io::Error> for PruningImportError {
    fn from(error: std::io::Error) -> Self {
        Self::TemporaryProofStorage(error.to_string())
    }
}

#[derive(Error, Debug, Clone)]
pub enum ProofWeakness {
    #[error("no sufficient blue work in order to replace the current DAG")]
    InsufficientBlueWork,

    #[error("no shared blocks with the known level DAGs, and not enough headers from levels higher than the existing block levels.")]
    NotEnoughHeaders,
}

pub type PruningImportResult<T> = std::result::Result<T, PruningImportError>;
