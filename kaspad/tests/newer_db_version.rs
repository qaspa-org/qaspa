use kaspa_consensus::consensus::factory::{LATEST_DB_VERSION, MultiConsensusManagementStore};
use kaspa_database::prelude::ConnBuilder;
use kaspad_lib::{args::Args, daemon::create_core_with_runtime};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

fn args(root: &Path) -> Args {
    Args {
        simnet: true,
        appdir: Some(root.to_str().unwrap().to_owned()),
        no_log_files: true,
        disable_dns_seeding: true,
        disable_upnp: true,
        ..Default::default()
    }
}

fn db_path(root: &Path) -> PathBuf {
    root.join(args(root).network().to_prefixed()).join("datadir")
}

fn open_metadata(root: &Path) -> MultiConsensusManagementStore {
    let db = ConnBuilder::default().with_db_path(db_path(root).join("meta")).with_files_limit(5).build().unwrap();
    MultiConsensusManagementStore::new(db)
}

const FIXTURE_ROOT: &str = "QASPA_NEWER_DB_TEST_FIXTURE_ROOT";

#[test]
#[ignore = "child process invoked explicitly by the database-version regression"]
fn newer_db_fixture_child() {
    let root = PathBuf::from(std::env::var_os(FIXTURE_ROOT).expect("isolated fixture directory required"));
    // Construct the actual daemon core but do not start network services.
    kaspa_alloc::init_allocator_with_default_settings();
    let (core, rpc) = create_core_with_runtime(&Default::default(), &args(&root), 128);
    drop(rpc);
    drop(core);
    println!("DB_FIXTURE_CONSTRUCTION_COMPLETED");
}

fn run_child(root: &Path, answer: &[u8]) -> Output {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "newer_db_fixture_child", "--ignored", "--nocapture"])
        .env(FIXTURE_ROOT, root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(answer).unwrap();
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            child.kill().unwrap();
            let output = child.wait_with_output().unwrap();
            panic!("database fixture timed out: {}", String::from_utf8_lossy(&output.stderr));
        }
        thread::sleep(Duration::from_millis(20));
    }
    child.wait_with_output().unwrap()
}

#[test]
fn newer_db_requires_confirmation_and_preserves_refused_data() {
    for (answer, approved) in [(b"n\n".as_slice(), false), (b"".as_slice(), false), (b"y\n".as_slice(), true)] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let path = db_path(root);
        fs::create_dir_all(path.join("meta")).unwrap();
        open_metadata(root).set_version(LATEST_DB_VERSION + 1).unwrap();
        let marker = path.join("preserve-fixture.txt");
        fs::write(&marker, b"test-only database data").unwrap();

        let output = run_child(root, answer);
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("newer Kaspad DB version"), "{stdout}");
        if approved {
            assert!(output.status.success(), "{stdout}\n{}", String::from_utf8_lossy(&output.stderr));
            assert!(stdout.contains("DB_FIXTURE_CONSTRUCTION_COMPLETED"));
            assert!(!marker.exists(), "approved reset did not replace the database");
            assert_eq!(open_metadata(root).version().unwrap(), LATEST_DB_VERSION);
        } else {
            assert_eq!(output.status.code(), Some(1), "{stdout}");
            assert!(!stdout.contains("DB_FIXTURE_CONSTRUCTION_COMPLETED"));
            assert_eq!(fs::read(marker).unwrap(), b"test-only database data");
            assert_eq!(open_metadata(root).version().unwrap(), LATEST_DB_VERSION + 1);
        }
    }
}
