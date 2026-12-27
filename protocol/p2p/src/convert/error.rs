use kaspa_consensus_core::subnets::SubnetworkConversionError;
use thiserror::Error;

#[derive(Clone, Debug, Error)]
pub enum ConversionError {
    #[error("General p2p conversion error")]
    General,

    #[error("empty or reversed pruning point range")]
    InvalidPruningRange,

    #[error("Compact target {0:#010x} has a shift or magnitude out of range")]
    InvalidCompactTarget(u32),

    #[error("Optional field is None while expected to be Some")]
    NoneValue,

    #[error("IP has illegal length {0}")]
    IllegalIPLength(usize),

    #[error("peer user agent exceeds the {0}-byte limit")]
    UserAgentTooLong(usize),

    #[error("Bytes size mismatch error {0}")]
    ArrayBytesSizeError(#[from] std::array::TryFromSliceError),

    #[error("Bytes size mismatch error {0}")]
    UintBytesSizeError(#[from] kaspa_math::uint::TryFromSliceError),

    #[error("Integer parsing error: {0}")]
    IntCastingError(#[from] std::num::TryFromIntError),

    #[error(transparent)]
    AddressParsingError(#[from] std::net::AddrParseError),

    #[error(transparent)]
    IdentityError(#[from] uuid::Error),

    #[error(transparent)]
    SubnetParsingError(#[from] SubnetworkConversionError),

    #[error(transparent)]
    CompressedParentsError(#[from] kaspa_consensus_core::errors::header::CompressedParentsError),
}
