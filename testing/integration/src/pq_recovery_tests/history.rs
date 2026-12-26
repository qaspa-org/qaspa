//! Private, single-writer history cache for the multi-day Testnet3 exercise.
//! A segment contains only ordinary blocks accepted on BOTH nodes. Restart
//! checks the original binary/profile, immutable wallet backup and externally
//! recorded tip, then revalidates every block on two fresh, isolated databases.
//! A partial segment is never a checkpoint. No database files are copied.
use super::*;
use bincode::Options;
use kaspa_consensus_core::block::{Block, MutableBlock};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    fs::{self, File},
    io::{Read, Write},
    os::{
        linux::net::SocketAddrExt,
        unix::{
            fs::{MetadataExt, PermissionsExt},
            net::{SocketAddr, UnixListener},
        },
    },
};

// The first segment includes the already signed historical spend. A retry
// never needs to reconstruct its random historical signing key.
pub(super) const SEGMENT: u64 = 2000;
const MAX_BYTES: u64 = 32 << 20;
type Record = (Header, Vec<Transaction>);

fn digest(path: &Path) -> String {
    let mut file = File::open(path).unwrap();
    assert!(file.metadata().unwrap().is_file());
    let mut sha = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let n = file.read(&mut buffer).unwrap();
        if n == 0 {
            break;
        }
        sha.update(&buffer[..n]);
    }
    format!("{:x}", sha.finalize())
}

fn publish(path: &Path, bytes: &[u8]) {
    let parent = path.parent().unwrap();
    let mut tmp = tempfile::NamedTempFile::new_in(parent).unwrap();
    tmp.write_all(bytes).unwrap();
    tmp.as_file().sync_all().unwrap();
    tmp.persist_noclobber(path).unwrap();
    File::open(parent).unwrap().sync_all().unwrap();
}

pub(super) fn observed_storage(source: &Path, archive: &Path, history: Option<&Path>) -> Value {
    let sample = |path: &Path, segments_only: bool| {
        let output = Command::new("df").arg("-Pk").arg(path).env("LC_ALL", "C").output().unwrap();
        assert!(output.status.success());
        let available_kib = std::str::from_utf8(&output.stdout)
            .unwrap()
            .lines()
            .last()
            .unwrap()
            .split_whitespace()
            .nth(3)
            .unwrap()
            .parse::<u64>()
            .unwrap();
        let (logical_bytes, vanished) = if segments_only {
            (
                fs::read_dir(path)
                    .unwrap()
                    .map(|p| p.unwrap().path())
                    .filter(|p| p.extension().is_some_and(|s| s == "blocks"))
                    .map(|p| fs::metadata(p).unwrap().len())
                    .sum::<u64>(),
                0,
            )
        } else {
            crate::pq_payment_tests::workload_directory_bytes(path)
        };
        json!({"device":fs::metadata(path).unwrap().dev(),"available_kib":available_kib,
            "logical_bytes":logical_bytes,"vanished":vanished})
    };
    json!({"source":sample(source,false),"archive":sample(archive,false),
        "sealed_block_segments":history.map(|path|sample(path,true))})
}

fn writer(root: &Path) -> UnixListener {
    assert!(root.is_absolute() && root.canonicalize().unwrap() == root, "private history needs an absolute, canonical directory");
    let meta = fs::symlink_metadata(root).unwrap();
    assert!(meta.is_dir() && meta.permissions().mode() & 0o777 == 0o700);
    assert_eq!(meta.uid(), fs::metadata("/proc/self").unwrap().uid());
    // An abstract socket is released on process death. RocksDB directories
    // are never reused or opened by a second job.
    let name = format!("qaspa-q6-{}-{}", meta.dev(), meta.ino());
    UnixListener::bind_addr(&SocketAddr::from_abstract_name(name.as_bytes()).unwrap())
        .expect("another history job owns this directory")
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("missing {name}"))
}

fn pin(params: &Params, blocks: u64) -> Value {
    crate::pq_payment_tests::testnet3::verify_profile(params);
    let file = |name: &str| {
        let path = PathBuf::from(env(name));
        assert!(path.is_absolute());
        digest(&path)
    };
    json!({
        "schema":"qaspa.private-history.v1","blocks":blocks,"segment":SEGMENT,
        "source":env("EXPECTED_SOURCE"),"source_tree":env("QASPA_RECOVERY_SOURCE_TREE"),
        "effective_profile":profile_evidence::effective_profile(params),
        "test_binary_sha256":digest(&std::env::current_exe().unwrap()),
        "cli_sha256":file("QASPA_RECOVERY_CLI_BIN"),"wallet_driver_sha256":file("QASPA_RECOVERY_WALLET_DRIVER"),
        "cli_session_sha256":file("QASPA_RECOVERY_CLI_SESSION"),
        "profile_fixture_sha256":format!("{:x}",Sha256::digest(include_bytes!("../../../fixtures/pq_testnet3.json"))),
        "isolation":{"dns":false,"upnp":false,"outbound_target":0,"utxo_index":true,"ram_scale":0.25}
    })
}

// Confirm both public provenance and the encrypted offline file before
// opening an attempt directory. Never regenerate keys on an existing prefix.
fn check_manifest(root: &Path, manifest: &Value, inputs: &Value) -> Result<(), &'static str> {
    let wallet = root.join("wallet");
    let backup = wallet.join("offline/covering.wallet");
    if manifest["inputs"] != *inputs {
        return Err("history binary, profile or provenance changed");
    }
    let prepared = &manifest["prepared"];
    if prepared["profile"] != PqProfile::Testnet3.name()
        || prepared["network_id"] != PqProfile::Testnet3.network_id().to_string()
        || prepared["original_home_removed_before_reward"] != true
        || prepared["initial_key_count"] != 5
        || wallet.join("origin").try_exists().unwrap()
    {
        return Err("wallet preparation is inconsistent with the pinned profile");
    }
    for key in ["source", "source_tree", "cli_sha256", "wallet_driver_sha256", "cli_session_sha256"] {
        if prepared[key] != inputs[key] {
            return Err("wallet preparation tools changed");
        }
    }
    if !fs::symlink_metadata(&backup).is_ok_and(|meta| meta.is_file()) || prepared["initial_backup_sha256"] != digest(&backup) {
        return Err("offline backup changed");
    }
    Ok(())
}

#[derive(Clone)]
pub(super) struct History {
    root: PathBuf,
    _writer: Arc<UnixListener>,
    pub attempt: PathBuf,
    pub manifest: Value,
    pub replay_blocks: u64,
    anchor: String,
}

impl History {
    pub async fn open(node: &Daemon, params: &Params, blocks: u64) -> Self {
        let root = PathBuf::from(env("QASPA_RECOVERY_HISTORY"));
        let guard = Arc::new(writer(&root));
        let params = params.clone();
        let inputs = tokio::task::spawn_blocking(move || pin(&params, blocks)).await.unwrap();
        let path = root.join("manifest.json");
        assert!(
            !root.join("wallet-attempt.json").try_exists().unwrap(),
            "wallet submission already attempted for this reward; retain the original journal for reconciliation"
        );
        let wallet = root.join("wallet");
        let backup = wallet.join("offline/covering.wallet");
        let resuming = path.try_exists().unwrap();
        if !resuming {
            assert!(fs::read_dir(&root).unwrap().next().is_none(), "refusing to initialize over unverified private data");
            assert!(std::env::var_os("QASPA_RECOVERY_RESUME").is_none());
            fs::create_dir(&wallet).unwrap();
            let prepared = recovery_wallet_phase(node, &wallet, "prepare", vec![]).await;
            assert_eq!(prepared["initial_backup_sha256"], digest(&backup));
            File::open(&backup).unwrap().sync_all().unwrap();
            File::open(backup.parent().unwrap()).unwrap().sync_all().unwrap();
            let new_address = || {
                address(PqProfile::Testnet3, &PaymentKey::generate_for_suite(PqProfile::Testnet3.payment_suite()).unwrap()).to_string()
            };
            let metadata = json!({"inputs":inputs,"prepared":prepared,"filler":new_address(),"recipient":new_address()});
            publish(&path, &serde_json::to_vec_pretty(&metadata).unwrap());
        }
        let manifest: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        check_manifest(&root, &manifest, &inputs).unwrap();
        let prepared = &manifest["prepared"];
        let mut anchor = digest(&path);
        let mut replay_blocks = 0;
        let mut segments = fs::read_dir(&root)
            .unwrap()
            .map(|p| p.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "blocks"))
            .collect::<Vec<_>>();
        segments.sort();
        for file in &segments {
            assert!(replay_blocks < blocks);
            replay_blocks = (replay_blocks + SEGMENT).min(blocks);
            assert_eq!(*file, segment_path(&root, replay_blocks), "history has a gap or extra segment");
        }
        if resuming {
            anchor = tokio::task::spawn_blocking(move || {
                for file in segments {
                    let meta = fs::symlink_metadata(&file).unwrap();
                    assert!(meta.is_file() && meta.len() <= MAX_BYTES);
                    let mut previous = [0; 64];
                    File::open(&file).unwrap().read_exact(&mut previous).unwrap();
                    assert_eq!(&previous, anchor.as_bytes(), "broken history chain");
                    anchor = digest(&file);
                }
                anchor
            })
            .await
            .unwrap();
            assert_eq!(env("QASPA_RECOVERY_RESUME"), anchor, "supply the last independently retained QUHASH_CHECKPOINT sha256");
        }
        eprintln!("QUHASH_CHECKPOINT height={replay_blocks} sha256={anchor} validated=false");
        let attempt = tempfile::Builder::new().prefix("attempt-").tempdir_in(&root).unwrap().keep();
        fs::create_dir(attempt.join("offline")).unwrap();
        let copy = attempt.join("offline/covering.wallet");
        fs::copy(&backup, &copy).unwrap();
        assert_eq!(digest(&copy), prepared["initial_backup_sha256"]);
        publish(&attempt.join("prepare.json"), &serde_json::to_vec(prepared).unwrap());
        Self { root, _writer: guard, attempt, manifest, replay_blocks, anchor }
    }

    pub fn checkpoint(&self, name: &str, report: &Value) {
        publish(&self.attempt.join(format!("{name}.json")), &serde_json::to_vec_pretty(report).unwrap());
    }

    pub async fn check_artifacts(&self, blocks: u64) {
        let inputs = tokio::task::spawn_blocking(move || pin(&PqProfile::Testnet3.params(), blocks)).await.unwrap();
        assert_eq!(self.manifest["inputs"], inputs, "qualification tools changed during history production");
        let original: Value = serde_json::from_slice(&fs::read(self.root.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(original, self.manifest);
        let prepared = &original["prepared"];
        let staged: Value = serde_json::from_slice(&fs::read(self.attempt.join("prepare.json")).unwrap()).unwrap();
        assert_eq!(&staged, prepared);
        assert_eq!(prepared["initial_backup_sha256"], digest(&self.root.join("wallet/offline/covering.wallet")));
        assert_eq!(prepared["initial_backup_sha256"], digest(&self.attempt.join("offline/covering.wallet")));
    }

    // The first CLI spend can become durable even if the observer exits before
    // a receipt. A fresh restore may not issue another spend for that input.
    pub fn fence_spend(&self, outpoint: &str, history_sha256: &str) {
        let intent = json!({
            "reward":outpoint,"history_sha256":history_sha256,"attempt":self.attempt.file_name().unwrap().to_str().unwrap()
        });
        publish(&self.root.join("wallet-attempt.json"), &serde_json::to_vec_pretty(&intent).unwrap());
    }

    // An already synchronized first receiver has the next point's body, so
    // reconnecting it would exercise ordinary sync. Give an isolated receiver
    // only the normally validated headers through P2. No body, row or cursor
    // is copied. The pruned source must supply all of those over real P2P.
    pub async fn prepare_catchup(&self, receiver: &Daemon, point: Hash, score: u64) {
        let genesis = PqProfile::Testnet3.params().genesis.hash;
        assert!(score > 0 && score.is_multiple_of(SEGMENT));
        let report: Value =
            serde_json::from_slice(&fs::read(self.attempt.join(format!("accepted-{score:010}.json"))).unwrap()).unwrap();
        assert_eq!(report["sink"], point.to_string());
        let mut history = self.clone();
        history.replay_blocks = score;
        history.anchor = report["sha256"].as_str().unwrap().to_owned();
        let receiver = manager(receiver);
        let started = Instant::now();
        tokio::task::spawn_blocking(move || {
            let session = receiver.consensus().unguarded_session_blocking();
            assert_eq!(session.get_sink(), genesis);
            assert_eq!(session.pruning_point(), genesis);
            let generation = session.utxo_set_generation();
            let mut journal = history.journal();
            let mut previous = genesis;
            for height in 1..=score {
                let header = journal.replay(height).unwrap().header;
                assert_eq!(header.direct_parents(), &[previous]);
                previous = header.hash;
                let validation = session.validate_and_insert_block(Block::from_header(header));
                assert_eq!(futures::executor::block_on(validation.block_task).unwrap(), BlockStatus::StatusHeaderOnly);
                if height.is_multiple_of(100_000) {
                    eprintln!("QUHASH_CATCHUP_HEADERS height={height} elapsed_ms={}", started.elapsed().as_millis());
                }
            }
            assert_eq!(journal.finish(), history.anchor);
            assert_eq!(previous, point);
            assert_eq!(session.get_headers_selected_tip(), point);
            assert_eq!(session.get_block_status(point), Some(BlockStatus::StatusHeaderOnly));
            assert_eq!(session.pruning_point(), genesis);
            assert_eq!(session.get_sink(), genesis);
            assert_eq!(session.utxo_set_generation(), generation);
            assert!(session.try_get_virtual_utxos(None, 1, false).unwrap().is_empty());
            history.checkpoint(
                "second-headers",
                &json!({
                    "point":point.to_string(),"headers":score,"segment_sha256":history.anchor,
                    "generation":generation,"sink":genesis.to_string(),"header_only":true,
                    "elapsed_ms":started.elapsed().as_millis()
                }),
            );
        })
        .await
        .unwrap();
    }

    pub async fn verify_archive(&self, node: &Daemon, seed: &Seed) {
        let manager = manager(node);
        let mut history = self.clone();
        history.replay_blocks = seed.blocks;
        history.anchor = seed.history_sha256.clone().unwrap();
        let expected = seed.sink;
        tokio::task::spawn_blocking(move || {
            let session = manager.consensus().unguarded_session_blocking();
            assert_eq!(session.get_sink(), expected);
            let mut records = history.journal();
            let mut previous = PqProfile::Testnet3.params().genesis.hash;
            for height in 1..=history.replay_blocks {
                let block = records.replay(height).unwrap();
                assert_eq!(block.header.direct_parents(), &[previous]);
                previous = block.header.hash;
                let stored = session.get_block(previous).unwrap();
                assert_eq!(stored.transactions.as_ref(), &block.transactions);
                assert_eq!(bincode::serialize(stored.header.as_ref()).unwrap(), bincode::serialize(&block.header).unwrap());
            }
            assert_eq!(records.finish(), history.anchor);
            assert_eq!(session.get_sink(), expected);
            assert_eq!(previous, expected);
        })
        .await
        .unwrap()
    }

    pub fn journal(&self) -> Journal {
        Journal {
            pause: None,
            nodes: None,
            history: self.clone(),
            prev: digest(&self.root.join("manifest.json")),
            pending: Vec::new(),
            replay: VecDeque::new(),
        }
    }
}

fn segment_path(root: &Path, height: u64) -> PathBuf {
    root.join(format!("{height:010}.blocks"))
}

pub(super) struct Journal {
    pub nodes: Option<[PathBuf; 2]>,
    pub pause: Option<tokio::sync::oneshot::Sender<(Seed, tokio::sync::oneshot::Sender<()>)>>,
    history: History,
    prev: String,
    pending: Vec<Record>,
    replay: VecDeque<Record>,
}

impl Journal {
    pub fn replay(&mut self, height: u64) -> Option<MutableBlock> {
        if height > self.history.replay_blocks {
            return None;
        }
        if self.replay.is_empty() {
            let last = (height + SEGMENT - 1).min(self.history.replay_blocks);
            let path = segment_path(&self.history.root, last);
            let mut bytes = Vec::new();
            File::open(&path).unwrap().take(MAX_BYTES + 1).read_to_end(&mut bytes).unwrap();
            assert!(bytes.len() as u64 <= MAX_BYTES && bytes.starts_with(self.prev.as_bytes()), "segment chain mismatch at {last}");
            let records: Vec<Record> = bincode::DefaultOptions::new()
                .with_fixint_encoding()
                .with_limit(MAX_BYTES)
                .reject_trailing_bytes()
                .deserialize(&bytes[64..])
                .unwrap();
            assert_eq!(records.len() as u64, last - height + 1);
            self.prev = format!("{:x}", Sha256::digest(bytes));
            if last == self.history.replay_blocks {
                assert_eq!(self.prev, self.history.anchor)
            }
            self.replay = records.into();
        }
        let (mut header, mut transactions) = self.replay.pop_front().unwrap();
        let cached = header.hash;
        header.finalize();
        assert_eq!(header.hash, cached);
        assert_eq!(header.blue_score, height);
        for tx in &mut transactions {
            let id = tx.id();
            tx.finalize();
            assert_eq!(tx.id(), id);
        }
        Some(MutableBlock::new(header, transactions))
    }

    pub fn accepted(&mut self, block: &Block, blocks: u64, elapsed: Duration) {
        let height = block.header.blue_score;
        let replay = height <= self.history.replay_blocks;
        if !replay {
            self.pending.push(((*block.header).clone(), (*block.transactions).clone()));
        }
        if !height.is_multiple_of(SEGMENT) && height != blocks {
            return;
        }
        if !replay {
            let mut data = self.prev.as_bytes().to_vec();
            bincode::serialize_into(&mut data, &self.pending).unwrap();
            assert!(data.len() as u64 <= MAX_BYTES);
            publish(&segment_path(&self.history.root, height), &data);
            self.prev = format!("{:x}", Sha256::digest(data));
            self.pending.clear();
        }
        let report = json!({"height":height,"sha256":self.prev,"sink":block.hash().to_string(),"daa":block.header.daa_score,
            "timestamp":block.header.timestamp,"work":format!("{:?}",block.header.blue_work),
            "commitment":block.header.utxo_commitment.to_string(),"replayed":replay,"elapsed_ms":elapsed.as_millis()});
        self.history.checkpoint(&format!("accepted-{height:010}"), &report);
        if let Some([source, archive]) = &self.nodes
            && (height == 10_000 || height.is_multiple_of(100_000) || height == blocks)
        {
            let sample = observed_storage(source, archive, Some(&self.history.root));
            self.history.checkpoint(&format!("disk-{height:010}"), &sample);
            eprintln!("QUHASH_STORAGE height={height} {sample}");
        }
        let marker = if replay { "QUHASH_REPLAY" } else { "QUHASH_CHECKPOINT" };
        eprintln!("{marker} height={height} sha256={} validated=true replay={replay} sink={}", self.prev, block.hash());
    }

    pub fn finish(&self) -> String {
        assert!(self.replay.is_empty() && self.pending.is_empty());
        self.prev.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, History) {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let guard = Arc::new(writer(&root));
        let attempt = root.join("observations");
        fs::create_dir(&attempt).unwrap();
        publish(&root.join("manifest.json"), b"{}");
        (directory, History { root, _writer: guard, attempt, manifest: json!({}), replay_blocks: 0, anchor: String::new() })
    }

    fn block(height: u64, parent: Hash) -> Block {
        let mut header = Header::from_precomputed_hash(Hash::default(), vec![parent]);
        header.blue_score = height;
        header.finalize();
        let tx = Transaction::new(0, vec![], vec![], height, SUBNETWORK_ID_NATIVE, 0, HISTORICAL_PAYLOAD.to_vec());
        Block::new(header, vec![tx])
    }

    #[test]
    fn quhash_history_replay_checks_identity_and_offline_backup_before_use() {
        let (_directory, state) = fixture();
        let backup = state.root.join("wallet/offline/covering.wallet");
        fs::create_dir_all(backup.parent().unwrap()).unwrap();
        publish(&backup, b"opaque fixture for checking backup identity");
        let profile = PqProfile::Testnet3;
        let inputs = json!({
            "source":"test-source","source_tree":"test-tree","cli_sha256":"cli",
            "wallet_driver_sha256":"driver","cli_session_sha256":"session",
            "effective_profile":profile_evidence::effective_profile(&profile.params())
        });
        let mut prepared = inputs.clone();
        prepared["initial_key_count"] = json!(5);
        prepared["profile"] = json!(profile.name());
        prepared["network_id"] = json!("testnet-3");
        prepared["original_home_removed_before_reward"] = json!(true);
        prepared["initial_backup_sha256"] = json!(digest(&backup));
        let bytes = serde_json::to_vec_pretty(&json!({"inputs":inputs, "prepared":prepared})).unwrap();
        let manifest: Value = serde_json::from_slice(&bytes).unwrap();
        check_manifest(&state.root, &manifest, &inputs).unwrap();
        for key in ["source", "source_tree", "cli_sha256", "wallet_driver_sha256", "cli_session_sha256", "effective_profile"] {
            let mut different = inputs.clone();
            different[key] = json!("foreign");
            assert_eq!(check_manifest(&state.root, &manifest, &different), Err("history binary, profile or provenance changed"));
        }
        fs::write(&backup, b"changed backup").unwrap();
        assert_eq!(check_manifest(&state.root, &manifest, &inputs), Err("offline backup changed"));
    }

    #[test]
    fn quhash_history_preserves_only_complete_segments_across_restart() {
        let (_directory, mut state) = fixture();
        let mut write = state.journal();
        let mut parent = Hash::default();
        let total = SEGMENT + 2;
        for height in 1..=SEGMENT {
            let next = block(height, parent);
            write.accepted(&next, total, Duration::ZERO);
            parent = next.hash();
        }
        let anchor = write.finish();
        write.accepted(&block(SEGMENT + 1, parent), total, Duration::ZERO);
        drop(write);
        assert!(!segment_path(&state.root, total).exists());
        assert_eq!(digest(&segment_path(&state.root, SEGMENT)), anchor);
        state.anchor = anchor.clone();
        state.replay_blocks = SEGMENT;
        let mut read = state.journal();
        let mut expected = Hash::default();
        for height in 1..=SEGMENT {
            let actual = read.replay(height).unwrap();
            let next = block(height, expected);
            assert_eq!(actual.header.hash, next.hash());
            assert_eq!(&actual.transactions, next.transactions.as_ref());
            expected = next.hash();
        }
        assert!(read.replay(SEGMENT + 1).is_none());
        assert_eq!(read.finish(), anchor);
        for height in SEGMENT + 1..=total {
            let next = block(height, expected);
            read.accepted(&next, total, Duration::ZERO);
            expected = next.hash();
        }
        assert_eq!(read.finish(), digest(&segment_path(&state.root, total)));
        assert_eq!(digest(&segment_path(&state.root, SEGMENT)), anchor);
    }

    #[test]
    #[should_panic(expected = "segment chain mismatch")]
    fn quhash_history_rejects_changed_manifest() {
        let (_directory, mut state) = fixture();
        let mut write = state.journal();
        write.accepted(&block(1, Hash::default()), 1, Duration::ZERO);
        state.replay_blocks = 1;
        state.anchor = write.finish();
        fs::write(state.root.join("manifest.json"), b"modified").unwrap();
        let _ = state.journal().replay(1);
    }

    #[test]
    #[should_panic(expected = "another history job")]
    fn quhash_history_rejects_concurrent_writer() {
        let (_directory, state) = fixture();
        let _duplicate = writer(&state.root);
    }
}
