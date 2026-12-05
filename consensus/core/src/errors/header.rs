use thiserror::Error;

#[derive(Error, Debug, Clone)]
pub enum CompressedParentsError {
    #[error("Parents by level exceeds maximum levels of 255")]
    LevelsExceeded,
    #[error("The first compressed parent level must have a positive cumulative count")]
    FirstCumulativeLevelMustBePositive,
    #[error("Parents by level are not strictly increasing")]
    LevelsNotStrictlyIncreasing,
    #[error("CompressedParents contains two runs with the same parents")]
    NotFullyCompressed,
    #[error("The total uncompressed parent count exceeds the configured maximum")]
    SizeExceeded,
}

pub type CompressedParentsResult<T> = std::result::Result<T, CompressedParentsError>;
