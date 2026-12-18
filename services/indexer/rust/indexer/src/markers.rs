//! Operator log markers: the lines that scripts wait for (services/e2e-tests/live-chain run.sh and integrated.sh,
//! services/release-bundle/pilot.sh `indexer_ready`). Each is defined once here and logged only from here; a consumer
//! matches the whole text. Change one only together with every consumer (I6.5; checked by
//! services/release-bundle/test_indexer_writer.py).

/// Logged once per process after the chain identity check passed and the SIGTERM/SIGINT handlers are installed,
/// right before indexing starts: TERM/KILL may be sent from here on.
pub const READY: &str = "Indexer writer ready: chain identity verified, indexing started.";

/// The last line of a graceful stop (SIGTERM/SIGINT): the staged blocks are stored and the bounded final acceptance
/// pass and the address mapper have ended.
pub const STOPPED: &str = "Indexer writer stopped cleanly.";
