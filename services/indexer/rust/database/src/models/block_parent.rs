/// Qaspa: a `block_parents` row (F20). Only direct parents are written; the level column of the Goose schema stays 0.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BlockParent {
    pub block_hash: String,
    pub parent_hash: String,
    pub parent_level: i16,
}
