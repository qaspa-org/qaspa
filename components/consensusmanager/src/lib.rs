use itertools::Itertools;
use kaspa_consensus_core::api::{ConsensusApi, DynConsensus};
use kaspa_core::{core::Core, debug, service::Service, warn};
use parking_lot::RwLock;
use std::{collections::VecDeque, ops::Deref, sync::Arc, thread::JoinHandle};

mod batch;
mod session;

pub use batch::BlockProcessingBatch;
pub use session::{
    ConsensusInstance, ConsensusProxy, ConsensusSessionBlocking, ConsensusSessionOwned, SessionLock, SessionReadGuard,
    SessionWriteGuard, spawn_blocking,
};

/// Consensus controller trait. Includes methods required to start/stop/control consensus, but which should not
/// be exposed to ordinary users
pub trait ConsensusCtl: Sync + Send {
    /// Initialize and start workers etc    
    fn start(&self) -> Vec<JoinHandle<()>>;

    /// Shutdown all workers and clear runtime resources
    fn stop(&self);

    /// Set as current active consensus
    fn make_active(&self) -> ConsensusResetResult;
}

pub type DynConsensusCtl = Arc<dyn ConsensusCtl>;

pub trait ConsensusFactory: Sync + Send {
    /// Load an instance of current active consensus or create one if no such exists
    fn new_active_consensus(&self) -> (ConsensusInstance, DynConsensusCtl);

    /// Create a new empty staging consensus
    fn new_staging_consensus(&self) -> (ConsensusInstance, DynConsensusCtl);

    fn try_new_active_consensus(&self) -> Result<(ConsensusInstance, DynConsensusCtl), String> {
        Ok(self.new_active_consensus())
    }

    fn try_new_staging_consensus(&self) -> Result<(ConsensusInstance, DynConsensusCtl), String> {
        Ok(self.new_staging_consensus())
    }

    /// Close the factory and cleanup any shared resources used by it
    fn close(&self);

    /// If the node is not configured as archival -- delete inactive consensus entries and their databases  
    fn delete_inactive_consensus_entries(&self);

    /// Delete the staging consensus entry and its database (this is done even if the node is archival
    /// since staging reflects non-final data)
    fn delete_staging_entry(&self);
}

/// Test-only mock factory
struct MockFactory;

impl ConsensusFactory for MockFactory {
    fn new_active_consensus(&self) -> (ConsensusInstance, DynConsensusCtl) {
        unimplemented!()
    }

    fn new_staging_consensus(&self) -> (ConsensusInstance, DynConsensusCtl) {
        unimplemented!()
    }

    fn close(&self) {
        unimplemented!()
    }

    fn delete_inactive_consensus_entries(&self) {
        unimplemented!()
    }

    fn delete_staging_entry(&self) {
        unimplemented!()
    }
}

pub type ConsensusResetResult = Result<(), String>;

/// Defines a trait which handles consensus resets for external parts of the system. We avoid using
/// the generic notification system since the reset needs to be handled synchronously in order to
/// retain state consistency
pub trait ConsensusResetHandler: Send + Sync {
    fn handle_consensus_reset(&self) -> ConsensusResetResult;
}

/// Wraps all needed structures required for interacting and controlling a consensus instance
struct ConsensusInner {
    consensus: ConsensusInstance,
    ctl: DynConsensusCtl,
}

impl ConsensusInner {
    fn new(consensus: ConsensusInstance, ctl: DynConsensusCtl) -> Self {
        Self { consensus, ctl }
    }
}

struct ManagerInner {
    /// Current consensus
    current: ConsensusInner,

    /// Service join handles
    handles: VecDeque<JoinHandle<()>>,

    /// Handlers called when the consensus is reset to a staging consensus
    consensus_reset_handlers: Vec<Arc<dyn ConsensusResetHandler>>,
}

impl ManagerInner {
    fn new(consensus: ConsensusInstance, ctl: DynConsensusCtl) -> Self {
        Self {
            current: ConsensusInner::new(consensus, ctl),
            handles: Default::default(),
            consensus_reset_handlers: Default::default(),
        }
    }
}

pub struct ConsensusManager {
    factory: Arc<dyn ConsensusFactory>,
    inner: RwLock<ManagerInner>,
}

impl ConsensusManager {
    pub const IDENT: &'static str = "consensus manager";

    pub fn new(factory: Arc<dyn ConsensusFactory>) -> Self {
        Self::try_new(factory).expect("cannot load active consensus")
    }

    pub fn try_new(factory: Arc<dyn ConsensusFactory>) -> Result<Self, String> {
        let (consensus, ctl) = factory.try_new_active_consensus()?;
        Ok(Self { factory, inner: RwLock::new(ManagerInner::new(consensus, ctl)) })
    }

    /// Creates a consensus manager with a fixed consensus. Will panic if staging API is used. To be
    /// used for test purposes only.
    pub fn from_consensus<T: ConsensusApi + ConsensusCtl + 'static>(consensus: Arc<T>) -> Self {
        let (consensus, ctl) = (consensus.clone() as DynConsensus, consensus as DynConsensusCtl);
        Self {
            factory: Arc::new(MockFactory),
            inner: RwLock::new(ManagerInner::new(ConsensusInstance::new(SessionLock::new(), consensus), ctl)),
        }
    }

    pub fn consensus(&self) -> ConsensusInstance {
        self.inner.read().current.consensus.clone()
    }

    pub fn new_staging_consensus(self: &Arc<Self>) -> StagingConsensus {
        self.try_new_staging_consensus().expect("cannot load staging consensus")
    }

    pub fn try_new_staging_consensus(self: &Arc<Self>) -> Result<StagingConsensus, String> {
        let (consensus, ctl) = self.factory.try_new_staging_consensus()?;
        Ok(StagingConsensus::new(self.clone(), ConsensusInner::new(consensus, ctl)))
    }

    pub fn register_consensus_reset_handler(&self, handler: Arc<dyn ConsensusResetHandler>) {
        self.inner.write().consensus_reset_handlers.push(handler);
    }

    fn worker(&self) {
        let handles = self.inner.read().current.ctl.clone().start();
        self.inner.write().handles.extend(handles);
        // If current consensus is switched, this loop will join the replaced handles, and will switch to waiting for the new ones
        let mut g = self.inner.write();
        while let Some(handle) = g.handles.pop_front() {
            drop(g);
            handle.join().unwrap();
            g = self.inner.write();
        }

        // All consensus instances have been shutdown and we are exiting, so close the factory. Internally this closes
        // the notification root sender channel, leading to a graceful shutdown of the notification sub-system.
        debug!("[Consensus manager] all consensus threads exited");
        self.factory.close();
    }

    pub fn delete_inactive_consensus_entries(&self) {
        self.factory.delete_inactive_consensus_entries();
    }

    pub fn delete_staging_entry(&self) {
        self.factory.delete_staging_entry();
    }

    /// Synchronously invokes all registered consensus-reset handlers.
    ///
    /// This is used to notify external system components that the consensus state
    /// has been explicitly reset. Handlers are invoked synchronously (rather than
    /// via the generic notification system) to ensure state consistency across
    /// components before normal operation resumes.
    pub fn invoke_consensus_reset_handlers(&self) -> ConsensusResetResult {
        let handlers = self.inner.read().consensus_reset_handlers.iter().cloned().collect_vec();
        for handler in handlers {
            handler.handle_consensus_reset()?;
        }
        Ok(())
    }

    /// A session can outlive its promotion or retirement. Reset only the installed
    /// generation and reject a concurrent swap before publishing stability.
    pub fn reset_consensus_generation(&self, expected: u64) -> ConsensusResetResult {
        let ensure_current = || {
            let current = self.consensus().unguarded_session_blocking().utxo_set_generation();
            if current != expected {
                return Err(format!("consensus reset expected generation {expected}, got {current}"));
            }
            Ok(())
        };
        ensure_current()?;
        self.invoke_consensus_reset_handlers()?;
        ensure_current()
    }
}

impl Service for ConsensusManager {
    fn ident(self: Arc<Self>) -> &'static str {
        Self::IDENT
    }

    fn start(self: Arc<Self>, _core: Arc<Core>) -> Vec<JoinHandle<()>> {
        vec![std::thread::spawn(move || self.worker())]
    }

    fn stop(self: Arc<Self>) {
        self.inner.read().current.ctl.clone().stop();
    }
}

pub struct StagingConsensus {
    manager: Arc<ConsensusManager>,
    staging: ConsensusInner,
    handles: VecDeque<JoinHandle<()>>,
}

impl StagingConsensus {
    fn new(manager: Arc<ConsensusManager>, staging: ConsensusInner) -> Self {
        let handles = VecDeque::from_iter(staging.ctl.start());
        Self { manager, staging, handles }
    }

    pub fn commit(self) -> ConsensusResetResult {
        let mut g = self.manager.inner.write();
        // Commit the exact directory before swapping references. On a failed
        // management write the old current instance must keep serving and the
        // staged database must remain available for diagnosis or recovery.
        if let Err(err) = self.staging.ctl.make_active() {
            drop(g);
            self.stop_workers();
            return Err(err);
        }
        let prev = std::mem::replace(&mut g.current, self.staging);
        g.handles.extend(self.handles);
        prev.ctl.stop();
        drop(g);
        self.manager.invoke_consensus_reset_handlers()?;
        // Drop `prev` so that deletion below succeeds
        drop(prev);
        // Staging was committed and is now the active consensus so we can delete
        // any previous, now inactive, consensus entries
        self.manager.delete_inactive_consensus_entries();
        Ok(())
    }

    fn stop_workers(mut self) -> Arc<ConsensusManager> {
        self.staging.ctl.stop();
        for handle in self.handles.drain(..) {
            if let Err(err) = handle.join() {
                let msg = if let Some(s) = err.as_ref().downcast_ref::<&str>() {
                    (*s).to_string()
                } else if let Some(s) = err.as_ref().downcast_ref::<String>() {
                    s.clone()
                } else {
                    "unknown panic payload".to_string()
                };
                warn!("[Consensus manager] staging consensus thread panicked during shutdown: {msg}");
            }
        }
        // Drop staging (and DB refs therein) so that the delete operation below succeeds
        drop(self.staging);
        self.manager
    }

    pub fn cancel(self) {
        self.stop_workers().delete_staging_entry();
    }
}

impl Deref for StagingConsensus {
    type Target = ConsensusInstance;

    fn deref(&self) -> &Self::Target {
        &self.staging.consensus
    }
}
