//! Qaspa private profile. This is an exact pairing with the admitted chain
//! and genesis and carries only combined frames and ordered UTXO ranges.
mod responder;
pub(crate) use responder::RequestPruningPointQuHashFlow;
pub const QUHASH_PROTOCOL_VERSION: u32 = 10;

// Per export reservation covers one producer build, two buffered replies
// and one pending transport dequeue. A peer runs a single serialized export.
pub(crate) const MAX_EXPORTS: usize = 8;
pub(crate) const MAX_QUEUE_ENVELOPE: usize = (1 << 20) + 9;
pub(crate) const EXPORT_CHANNEL_CAPACITY: usize = 2;
pub(crate) const EXPORT_BYTES: usize = MAX_QUEUE_ENVELOPE * (EXPORT_CHANNEL_CAPACITY + 2);
