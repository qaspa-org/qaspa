//! In-process barriers for the isolated, short-depth two-daemon fixture.
//! No remote control, profile switch, synthetic data or replacement import.
//! The sender stops polling its bounded channel until the receiving router
//! closes. The normal flow observes EOF and owns release of its import lease.
use crate::flow_context::FlowContext;
use kaspa_consensusmanager::ConsensusManager;
use kaspa_hashes::Hash;
use kaspa_p2p_lib::{
    Router,
    common::ProtocolError,
    pb::{KaspadMessage, kaspad_message::Payload},
};
use parking_lot::Mutex;
use std::{
    sync::{Arc, Weak},
    time::Duration,
};
use tokio::sync::Notify;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boundary {
    BeforeFirstChunk,
    AfterRows,
    DuringReset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Branch {
    HeadersProof,
    PruningCatchUp,
    Resume,
}

#[derive(Default, Clone, Debug)]
pub struct Observation {
    pub branches: Vec<Branch>,
    pub queue_starts: Vec<u64>,
    pub row_starts: Vec<Hash>,
    pub disconnected: bool,
    pub first_rows: usize,
    pub reset_pending_frames: Option<u64>,
    pub overrides: usize,
}

pub struct Disconnect {
    source: Weak<ConsensusManager>,
    receiver: Weak<ConsensusManager>,
    point: Hash,
    boundary: Boundary,
    trace: Mutex<Observation>,
    resume: Notify,
}

// Never retain a stopped daemon, its storage, or its peer sessions here.
static ACTIVE: Mutex<Vec<Weak<Disconnect>>> = Mutex::new(Vec::new());

impl Disconnect {
    pub fn arm(source: &Arc<ConsensusManager>, receiver: &Arc<ConsensusManager>, point: Hash, boundary: Boundary) -> Arc<Self> {
        assert!(!Arc::ptr_eq(source, receiver));
        let mut probes = ACTIVE.lock();
        probes.retain(|probe| probe.strong_count() != 0);
        let probe = Arc::new(Self {
            source: Arc::downgrade(source),
            receiver: Arc::downgrade(receiver),
            point,
            boundary,
            trace: Mutex::default(),
            resume: Notify::new(),
        });
        assert!(
            !probes
                .iter()
                .filter_map(Weak::upgrade)
                .any(|p| !p.trace.lock().disconnected && (p.source.ptr_eq(&probe.source) || p.receiver.ptr_eq(&probe.receiver)))
        );
        probes.push(Arc::downgrade(&probe));
        probe
    }

    pub fn observation(&self) -> Observation {
        self.trace.lock().clone()
    }

    pub(crate) fn sender(ctx: &FlowContext, point: Hash) -> Option<Arc<Self>> {
        Self::find(ctx, point, |p| &p.source)
    }
    pub(crate) fn receiver(ctx: &FlowContext, point: Hash) -> Option<Arc<Self>> {
        Self::find(ctx, point, |p| &p.receiver)
    }

    fn find(ctx: &FlowContext, point: Hash, role: fn(&Self) -> &Weak<ConsensusManager>) -> Option<Arc<Self>> {
        if !ctx.config.is_short_quhash_fixture() {
            return None;
        }
        let manager = Arc::downgrade(&ctx.consensus_manager);
        ACTIVE
            .lock()
            .iter()
            .rev()
            .filter_map(Weak::upgrade)
            .find(|p| p.point == point && role(p).ptr_eq(&manager) && !p.trace.lock().disconnected)
    }

    pub(crate) fn branch(&self, branch: Branch) {
        self.trace.lock().branches.push(branch);
    }

    pub(crate) fn queue(&self, offset: u64) {
        self.trace.lock().queue_starts.push(offset);
    }
    pub(crate) fn rows(&self, prefix: Hash) {
        self.trace.lock().row_starts.push(prefix);
    }

    pub(crate) fn with_small_rows(&self) -> bool {
        self.boundary == Boundary::AfterRows
    }

    pub(crate) fn pause_after(&self, msg: &KaspadMessage) -> bool {
        match (self.boundary, &msg.payload) {
            (Boundary::BeforeFirstChunk, Some(Payload::QuHashMetadata(_))) => true,
            (Boundary::AfterRows, Some(Payload::PruningPointUtxoSetChunk(rows))) => {
                let mut trace = self.trace.lock();
                if trace.first_rows != 0 {
                    return false;
                }
                trace.first_rows = rows.outpoint_and_utxo_entry_pairs.len();
                true
            }
            _ => false,
        }
    }

    pub(crate) async fn wait_for_disconnect(&self) -> Result<(), ProtocolError> {
        let timeout = Duration::from_secs(15);
        tokio::time::timeout(timeout, self.resume.notified()).await.map_err(|_| ProtocolError::Timeout(timeout))
    }

    pub(crate) async fn disconnect(&self, boundary: Boundary, router: &Arc<Router>) {
        if self.boundary != boundary {
            return;
        }
        if boundary == Boundary::DuringReset {
            // Called from the existing blocking install worker before the
            // actual reset callback. A disconnect cannot stand in for a
            // failed reset. Allow the in-flight local install to finish.
            let session = self.receiver.upgrade().unwrap().consensus().unguarded_session_blocking();
            assert!(!session.is_pruning_utxoset_stable());
            let (point, frames, bucket) = session.quhash_import_progress().unwrap().unwrap();
            assert_eq!(point, self.point);
            assert!(frames > 0 && bucket.is_none());
            self.trace.lock().reset_pending_frames = Some(frames);
        }
        assert!(router.close().await);
        self.trace.lock().disconnected = true;
        self.resume.notify_one();
    }

    pub(crate) fn installed(&self) {
        self.trace.lock().overrides += 1;
    }
}
