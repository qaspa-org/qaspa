use super::{Consensus, factory::MultiConsensusManagementStore};
use kaspa_consensusmanager::{ConsensusCtl, ConsensusResetResult};
use kaspa_database::prelude::DB;
use parking_lot::RwLock;
use std::{
    path::PathBuf,
    sync::{Arc, Weak},
    thread::JoinHandle,
};

pub struct Ctl {
    management_store: Arc<RwLock<MultiConsensusManagementStore>>,
    _consensus_db_ref: Weak<DB>,
    consensus_db_path: PathBuf,
    consensus: Arc<Consensus>,
}

impl Ctl {
    pub fn new(
        management_store: Arc<RwLock<MultiConsensusManagementStore>>,
        consensus_db: Arc<DB>,
        consensus: Arc<Consensus>,
    ) -> Self {
        let consensus_db_path = consensus_db.path().to_owned();
        let _consensus_db_ref = Arc::downgrade(&consensus_db);
        Self { management_store, _consensus_db_ref, consensus_db_path, consensus }
    }
}

impl ConsensusCtl for Ctl {
    fn start(&self) -> Vec<JoinHandle<()>> {
        self.consensus.run_processors()
    }

    fn stop(&self) {
        self.consensus.signal_exit()
    }

    fn make_active(&self) -> ConsensusResetResult {
        self.management_store
            .write()
            .commit_staging_consensus_for(&self.consensus_db_path)
            .map_err(|error| format!("staging consensus promotion failed: {error}"))
    }
}

/// Impl for test purposes
impl ConsensusCtl for Consensus {
    fn start(&self) -> Vec<JoinHandle<()>> {
        self.run_processors()
    }

    fn stop(&self) {
        self.signal_exit()
    }

    fn make_active(&self) -> ConsensusResetResult {
        unimplemented!()
    }
}
