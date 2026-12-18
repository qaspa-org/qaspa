use kaspa_consensus::{
    consensus::factory::{LATEST_DB_VERSION, MultiConsensusManagementStore},
    params::Params,
};
use kaspa_consensus_core::config::ConfigBuilder;
use kaspa_database::{
    prelude::{ConnBuilder, DbWriter, DirectDbWriter},
    registry::DatabaseStorePrefixes,
};
use kaspad_lib::{args::Args, daemon::create_core_with_runtime};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Output, Stdio},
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

fn max_block_level(root: &Path) -> u8 {
    let args = args(root);
    let params: Params = args.network().into();
    ConfigBuilder::new(params)
        .adjust_perf_params_to_consensus_params()
        .apply_args(|config| args.apply_to_config(config))
        .build()
        .max_block_level
}

fn active_consensus_db_path(root: &Path) -> PathBuf {
    let metadata = open_metadata(root);
    let directory = metadata.active_consensus_dir_name().unwrap().expect("simnet fixture must have an active consensus");
    db_path(root).join("consensus").join(directory)
}

fn relation_key(prefix: DatabaseStorePrefixes, level: u8) -> Vec<u8> {
    vec![prefix as u8, level, 0]
}

fn assert_v6_migration_fixture(root: &Path, max_level: u8) {
    let metadata = open_metadata(root);
    assert_eq!(metadata.version().unwrap(), LATEST_DB_VERSION);
    let directory = metadata.active_consensus_dir_name().unwrap().expect("migrated DB must retain its active consensus");
    drop(metadata);

    let consensus_db =
        ConnBuilder::default().with_db_path(db_path(root).join("consensus").join(directory)).with_files_limit(10).build().unwrap();
    let end_level = max_level.checked_add(1).expect("maximum block level must leave an exclusive end level");
    for prefix in [DatabaseStorePrefixes::RelationsParents, DatabaseStorePrefixes::RelationsChildren] {
        assert!(consensus_db.get_pinned(relation_key(prefix, 0)).unwrap().is_some(), "level zero must be retained for {prefix:?}");
        assert!(consensus_db.get_pinned(relation_key(prefix, 1)).unwrap().is_none(), "level one must be removed for {prefix:?}");
        assert!(
            consensus_db.get_pinned(relation_key(prefix, max_level)).unwrap().is_none(),
            "maximum level must be removed for {prefix:?}"
        );
        assert!(
            consensus_db.get_pinned(relation_key(prefix, end_level)).unwrap().is_some(),
            "exclusive end level must be preserved for {prefix:?}"
        );
    }
}

/// The full exit status of a child: how it ended (exit code, or the signal that ended it and whether it dumped core)
/// and its debug form, so a child that a signal ended is never reported as just a missing exit code.
fn describe_status(status: &ExitStatus) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        format!(
            "{status:?} (code {:?}, signal {:?}, core dumped {}, stopped signal {:?})",
            status.code(),
            status.signal(),
            status.core_dumped(),
            status.stopped_signal()
        )
    }
    #[cfg(not(unix))]
    {
        format!("{status:?} (code {:?})", status.code())
    }
}

/// Everything a failed assertion on a child needs: its full exit status, stdout and stderr.
fn describe(output: &Output) -> String {
    format!(
        "exit status: {}\n--- stdout ---\n{}\n--- stderr ---\n{}",
        describe_status(&output.status),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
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
            panic!("database fixture timed out:\n{}", describe(&output));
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
        let case = format!("answer {:?}", String::from_utf8_lossy(answer));
        assert!(stdout.contains("newer Kaspad DB version"), "{case}: {}", describe(&output));
        if approved {
            assert!(output.status.success(), "{case}: {}", describe(&output));
            assert!(stdout.contains("DB_FIXTURE_CONSTRUCTION_COMPLETED"), "{case}: {}", describe(&output));
            assert!(!marker.exists(), "approved reset did not replace the database");
            assert_eq!(open_metadata(root).version().unwrap(), LATEST_DB_VERSION);
        } else {
            assert_eq!(output.status.code(), Some(1), "{case}: {}", describe(&output));
            assert!(!stdout.contains("DB_FIXTURE_CONSTRUCTION_COMPLETED"), "{case}: {}", describe(&output));
            assert_eq!(fs::read(marker).unwrap(), b"test-only database data");
            assert_eq!(open_metadata(root).version().unwrap(), LATEST_DB_VERSION + 1);
        }
    }
}

#[test]
fn v5_database_migrates_and_reopens_preserving_level_zero_relations() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();

    // Create a real simnet daemon database first, including its genesis and active consensus.
    let initial = run_child(root, b"y\n");
    assert!(initial.status.success(), "initial daemon fixture failed:\n{}", describe(&initial));
    assert!(String::from_utf8_lossy(&initial.stdout).contains("DB_FIXTURE_CONSTRUCTION_COMPLETED"), "{}", describe(&initial));

    let max_level = max_block_level(root);
    assert!(max_level > 1, "fixture requires a non-genesis maximum level");
    let end_level = max_level.checked_add(1).expect("maximum block level must leave an exclusive end level");
    let consensus_path = active_consensus_db_path(root);
    let mut metadata = open_metadata(root);
    metadata.set_version(5).unwrap();
    drop(metadata);

    let consensus_db = ConnBuilder::default().with_db_path(consensus_path).with_files_limit(10).build().unwrap();
    let mut writer = DirectDbWriter::new(&consensus_db);
    for prefix in [DatabaseStorePrefixes::RelationsParents, DatabaseStorePrefixes::RelationsChildren] {
        for level in [0, 1, max_level, end_level] {
            writer.put(relation_key(prefix, level), b"legacy relation").unwrap();
        }
    }
    drop(writer);
    drop(consensus_db);

    // This invokes the actual daemon startup migration and explicitly accepts the safe v5 upgrade.
    let upgraded = run_child(root, b"y\n");
    assert!(upgraded.status.success(), "v5 migration failed:\n{}", describe(&upgraded));
    assert_v6_migration_fixture(root, max_level);

    // A second daemon startup proves the upgraded database is reusable without another prompt.
    let restarted = run_child(root, b"");
    assert!(restarted.status.success(), "reopened v6 daemon fixture failed:\n{}", describe(&restarted));
    assert_v6_migration_fixture(root, max_level);
}
