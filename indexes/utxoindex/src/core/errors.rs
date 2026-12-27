use std::io;
use thiserror::Error;

use crate::IDENT;
use kaspa_database::prelude::StoreError;

/// Errors originating from the [`UtxoIndex`](crate::UtxoIndex).
#[derive(Error, Debug)]
pub enum UtxoIndexError {
    #[error("[{IDENT}]: failed to read virtual UTXO page: {0}")]
    VirtualRead(#[from] kaspa_consensus_core::errors::consensus::ConsensusError),

    #[error("[{IDENT}]: {0}")]
    StoreAccessError(#[from] StoreError),

    #[error("[{IDENT}]: {0}")]
    DBResetError(#[from] io::Error),

    #[error("[{IDENT}]: discarded UTXO notification from generation {received}; index generation is {expected:?}")]
    StaleGeneration { received: u64, expected: Option<u64> },
}

/// Results originating from the [`UtxoIndex`](crate::UtxoIndex).
pub type UtxoIndexResult<T> = Result<T, UtxoIndexError>;
