//! A declined startup confirmation (#111): the constructor returns the refusal with every database closed, and the CLI
//! then exits with code 1 and no signal. Before the fix the process exited from inside the constructor while the meta
//! DB and the stores holding clones of it were still open, and the refused child sometimes died of a signal.

use kaspa_consensus::consensus::factory::{LATEST_DB_VERSION, MultiConsensusManagementStore};
use kaspa_database::prelude::ConnBuilder;
use kaspad_lib::{
    args::Args,
    daemon::{StartupRefused, create_core_with_runtime, try_create_core_with_runtime},
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

const FIXTURE_ROOT: &str = "QASPA_STARTUP_REFUSAL_FIXTURE_ROOT";
const FIXTURE_MODE: &str = "QASPA_STARTUP_REFUSAL_FIXTURE_MODE";
const HANDLES_RELEASED: &str = "STARTUP_REFUSAL_HANDLES_RELEASED";
const CONSTRUCTED: &str = "STARTUP_REFUSAL_CONSTRUCTED";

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

/// A database from a newer node: startup asks to delete it, and a refusal must leave it as it was.
fn newer_db_fixture(root: &Path) -> PathBuf {
    let path = db_path(root);
    fs::create_dir_all(path.join("meta")).unwrap();
    open_metadata(root).set_version(LATEST_DB_VERSION + 1).unwrap();
    let marker = path.join("preserve-fixture.txt");
    fs::write(&marker, b"test-only database data").unwrap();
    marker
}

#[test]
#[ignore = "child process invoked explicitly by the startup refusal regressions"]
fn startup_refusal_fixture_child() {
    let root = PathBuf::from(std::env::var_os(FIXTURE_ROOT).expect("isolated fixture directory required"));
    kaspa_alloc::init_allocator_with_default_settings();
    match std::env::var(FIXTURE_MODE).as_deref() {
        // The library path: the refusal comes back as a value, and the meta DB can be opened again in this same
        // process. RocksDB refuses a second open of a path while any handle to it is alive in the process, so this
        // shows that every handle the constructor opened has been dropped.
        Ok("library") => match try_create_core_with_runtime(&Default::default(), &args(&root), 128) {
            Ok(_) => println!("{CONSTRUCTED}"),
            Err(StartupRefused(reason)) => {
                assert_eq!(open_metadata(&root).version().unwrap(), LATEST_DB_VERSION + 1);
                println!("{HANDLES_RELEASED}: {reason}");
            }
        },
        // The exiting wrapper `create_core_with_runtime` (what the kaspad binary calls), run in this libtest child
        // with a default `Runtime`: it exits with code 1 after the handles are dropped. This is not an execution of
        // the shipped kaspad binary and its logger setup.
        Ok("cli") => {
            let (core, rpc) = create_core_with_runtime(&Default::default(), &args(&root), 128);
            drop(rpc);
            drop(core);
            println!("{CONSTRUCTED}");
        }
        other => panic!("unknown fixture mode {other:?}"),
    }
}

fn run_child(root: &Path, mode: &str, answer: &[u8]) -> Output {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "startup_refusal_fixture_child", "--ignored", "--nocapture"])
        .env(FIXTURE_ROOT, root)
        .env(FIXTURE_MODE, mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(answer).unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            child.kill().unwrap();
            let output = child.wait_with_output().unwrap();
            panic!("startup refusal fixture timed out:\n{}", describe(&output));
        }
        thread::sleep(Duration::from_millis(20));
    }
    child.wait_with_output().unwrap()
}

fn describe(output: &Output) -> String {
    #[cfg(unix)]
    let signal = {
        use std::os::unix::process::ExitStatusExt;
        format!(", signal {:?}, core dumped {}", output.status.signal(), output.status.core_dumped())
    };
    #[cfg(not(unix))]
    let signal = String::new();
    format!(
        "exit status {:?} (code {:?}{signal})\n--- stdout ---\n{}\n--- stderr ---\n{}",
        output.status,
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn a_refused_confirmation_is_returned_with_every_database_closed() {
    for answer in [b"n\n".as_slice(), b"".as_slice()] {
        let temp = tempfile::tempdir().unwrap();
        let marker = newer_db_fixture(temp.path());
        let output = run_child(temp.path(), "library", answer);
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{}", describe(&output));
        assert!(stdout.contains(HANDLES_RELEASED), "{}", describe(&output));
        assert!(!stdout.contains(CONSTRUCTED), "{}", describe(&output));
        assert_eq!(fs::read(marker).unwrap(), b"test-only database data");
        assert_eq!(open_metadata(temp.path()).version().unwrap(), LATEST_DB_VERSION + 1);
    }
}

/// The exiting wrapper, repeated: the flake in #111 was intermittent, so one run would prove little. It runs in a
/// libtest child with a default `Runtime`, not as the shipped kaspad binary.
#[test]
fn a_refused_confirmation_exits_the_cli_with_code_one_and_no_signal() {
    for run in 0..10 {
        let temp = tempfile::tempdir().unwrap();
        let marker = newer_db_fixture(temp.path());
        let output = run_child(temp.path(), "cli", b"n\n");
        assert_eq!(output.status.code(), Some(1), "run {run}: {}", describe(&output));
        assert!(String::from_utf8_lossy(&output.stdout).contains("newer Kaspad DB version"), "run {run}: {}", describe(&output));
        assert!(!String::from_utf8_lossy(&output.stdout).contains(CONSTRUCTED), "run {run}: {}", describe(&output));
        assert_eq!(fs::read(marker).unwrap(), b"test-only database data");
        assert_eq!(open_metadata(temp.path()).version().unwrap(), LATEST_DB_VERSION + 1);
    }
}

/// The premise of the library test: while any handle to the meta DB is alive in the process, opening it again fails.
#[test]
fn the_meta_db_cannot_be_opened_twice_in_one_process() {
    let temp = tempfile::tempdir().unwrap();
    newer_db_fixture(temp.path());
    let held = open_metadata(temp.path());
    let second = std::panic::catch_unwind(|| open_metadata(temp.path()));
    assert!(second.is_err(), "a second open succeeded while a handle was alive");
    drop(held);
    assert_eq!(open_metadata(temp.path()).version().unwrap(), LATEST_DB_VERSION + 1);
}
