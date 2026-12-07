//! Isolated real DB/WriteBatch smoke: synthetic byte values, not native consensus or power-loss E2E.
use kaspa_database::prelude::{BatchDbWriter, ConnBuilder, DB, DbWriter};
use rocksdb::{IteratorMode, WriteBatch, WriteOptions};
use std::{collections::BTreeMap, path::PathBuf, process::Command, sync::Arc};

type State = BTreeMap<Vec<u8>, Vec<u8>>;
const PHASES: [&str; 4] = ["records", "events", "meta", "committed"];

fn state(epoch: u8) -> State {
    let mut state = State::new();
    for i in 0u32..1024 {
        let mut k = vec![b'u'];
        k.extend(i.to_le_bytes());
        let mut v = i.to_le_bytes().to_vec();
        v.push(if i < 32 { epoch } else { 0 });
        state.insert(k, v);
    }
    for i in 0u32..64 {
        let mut k = vec![b'e'];
        k.extend(i.to_le_bytes());
        state.insert(k, vec![epoch, (i % 2) as u8]);
    }
    state.insert(b"m/epoch".to_vec(), vec![epoch]);
    state.insert(b"m/queue-marker".to_vec(), vec![epoch; 32]);
    state.insert(b"m/trie-marker".to_vec(), vec![epoch.wrapping_add(1); 32]);
    state
}

fn open(path: PathBuf) -> Arc<DB> {
    ConnBuilder::default().with_db_path(path).with_files_limit(10).build().unwrap()
}

fn publish(db: &DB, epoch: u8, sync: bool, cut: Option<&str>) {
    let next = state(epoch);
    let mut batch = WriteBatch::default();
    for (prefix, phase) in [(b'u', "records"), (b'e', "events"), (b'm', "meta")] {
        let mut writer = BatchDbWriter::new(&mut batch);
        for (k, v) in next.iter().filter(|(k, _)| k[0] == prefix) {
            writer.put(k, v).unwrap();
        }
        if cut == Some(phase) {
            std::process::exit(77);
        }
    }
    if sync {
        let mut options = WriteOptions::default();
        options.set_sync(true);
        db.write_opt(batch, &options).unwrap();
    } else {
        db.write(batch).unwrap();
    }
    if cut == Some("committed") {
        std::process::exit(77);
    }
}

#[test]
#[ignore = "invoked only by isolated parent smoke"]
fn rq01_child() {
    let path = PathBuf::from(std::env::var_os("RQ01_DB_PATH").expect("child path"));
    let epoch = std::env::var("RQ01_DB_EPOCH").unwrap().parse::<u8>().unwrap();
    let sync = std::env::var("RQ01_DB_SYNC").unwrap() == "1";
    let phase = std::env::var("RQ01_DB_PHASE").unwrap();
    publish(&open(path), epoch, sync, Some(&phase));
    panic!("child failed to exit at requested cut");
}

#[test]
#[ignore = "isolated real RocksDB research, no new required check"]
fn rq01_writebatch_recovery() {
    let mut checks = 0;
    for sync in [false, true] {
        for epoch in [1u8, 2] {
            for phase in PHASES {
                let temp = tempfile::tempdir().unwrap();
                let path = temp.path().join("db");
                let before = epoch - 1;
                {
                    let db = open(path.clone());
                    publish(&db, before, sync, None);
                }
                let status = Command::new(std::env::current_exe().unwrap())
                    .args(["--ignored", "--exact", "rq01_child", "--nocapture"])
                    .env("RQ01_DB_PATH", &path)
                    .env("RQ01_DB_EPOCH", epoch.to_string())
                    .env("RQ01_DB_SYNC", if sync { "1" } else { "0" })
                    .env("RQ01_DB_PHASE", phase)
                    .status()
                    .unwrap();
                assert_eq!(status.code(), Some(77));
                let db = open(path);
                let observed: State = db
                    .iterator(IteratorMode::Start)
                    .map(|row| {
                        let (key, value) = row.unwrap();
                        (key.to_vec(), value.to_vec())
                    })
                    .collect();
                let expected = if phase == "committed" { epoch } else { before };
                assert_eq!(observed, state(expected));
                println!("RQ01_ROCKSDB sync={sync} epoch={epoch} cut={phase} recovered={expected} PASS");
                checks += 1;
            }
        }
    }
    assert_eq!(checks, 16);
}
