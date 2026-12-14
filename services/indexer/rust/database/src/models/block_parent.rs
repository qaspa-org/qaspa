/// Qaspa: a `block_parents` row (F20). Every level is stored; a parent repeated on a higher level keeps its first.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BlockParent {
    pub block_hash: String,
    pub parent_hash: String,
    pub parent_level: i16,
}
