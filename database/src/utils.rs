use crate::prelude::DB;
use std::{io, sync::Weak};
use tempfile::TempDir;

#[derive(Default)]
pub struct DbLifetime {
    weak_db_ref: Weak<DB>,
    optional_tempdir: Option<TempDir>,
}

impl DbLifetime {
    pub fn new(tempdir: TempDir, weak_db_ref: Weak<DB>) -> Self {
        Self { optional_tempdir: Some(tempdir), weak_db_ref }
    }

    /// Tracks the DB reference and makes sure all strong refs are cleaned up
    /// but does not remove the DB from disk when dropped.
    pub fn without_destroy(weak_db_ref: Weak<DB>) -> Self {
        Self { optional_tempdir: None, weak_db_ref }
    }
}

impl Drop for DbLifetime {
    fn drop(&mut self) {
        for _ in 0..16 {
            if self.weak_db_ref.strong_count() > 0 {
                // Sometimes another thread is shuting-down and cleaning resources
                std::thread::sleep(std::time::Duration::from_millis(1000));
            } else {
                break;
            }
        }
        assert_eq!(self.weak_db_ref.strong_count(), 0, "DB is expected to have no strong references when lifetime is dropped");
        if let Some(dir) = self.optional_tempdir.take() {
            let options = rocksdb::Options::default();
            let path_buf = dir.path().to_owned();
            let path = path_buf.to_str().unwrap();
            <rocksdb::DBWithThreadMode<rocksdb::MultiThreaded>>::destroy(&options, path)
                .expect("DB is expected to be deletable since there are no references to it");
        }
    }
}

/// Creates a randomly named directory directly in the OS temporary root.
/// The root must prevent other users from replacing entries owned by this process.
pub fn get_kaspa_tempdir() -> io::Result<TempDir> {
    let mut builder = tempfile::Builder::new();
    builder.prefix("rusty-kaspa-").rand_bytes(12);
    #[cfg(all(unix, not(target_os = "wasi")))]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    builder.tempdir()
}

/// Creates a temporary DB, returning directory, file descriptor reservation and database open errors.
/// Callers must keep the `DbLifetime` guard for as long as they wish the DB to exist.
#[macro_export]
macro_rules! try_create_temp_db {
    ($conn_builder: expr) => {{
        $crate::utils::get_kaspa_tempdir().and_then(|db_tempdir| {
            let db_path = db_tempdir.path().to_owned();
            let db = $conn_builder.with_db_path(db_path).build()?;
            Ok(($crate::utils::DbLifetime::new(db_tempdir, std::sync::Arc::downgrade(&db)), db))
        })
    }};
}

/// Creates a temporary DB, panicking on setup errors.
/// Callers must keep the `DbLifetime` guard for as long as they wish the DB to exist.
#[macro_export]
macro_rules! create_temp_db {
    ($conn_builder: expr) => {{ $crate::try_create_temp_db!($conn_builder).expect("failed to create temporary database") }};
}

/// Creates a DB within the provided directory path.
/// Callers must keep the `TempDbLifetime` guard for as long as they wish the DB instance to exist.
#[macro_export]
macro_rules! create_permanent_db {
    ($db_path: expr, $conn_builder: expr) => {{
        let db_dir = std::path::PathBuf::from($db_path);
        if let Err(e) = std::fs::create_dir(db_dir.as_path()) {
            match e.kind() {
                std::io::ErrorKind::AlreadyExists => panic!("The directory {db_dir:?} already exists"),
                _ => panic!("{e}"),
            }
        }
        let db = $conn_builder.with_db_path(db_dir).build().unwrap();
        ($crate::utils::DbLifetime::without_destroy(std::sync::Arc::downgrade(&db)), db)
    }};
}

/// Loads an existing DB from the provided directory path.
/// Callers must keep the `TempDbLifetime` guard for as long as they wish the DB instance to exist.
#[macro_export]
macro_rules! load_existing_db {
    ($db_path: expr, $conn_builder: expr) => {{
        let db_dir = std::path::PathBuf::from($db_path);
        let db = $conn_builder.with_db_path(db_dir).with_create_if_missing(false).build().unwrap();
        ($crate::utils::DbLifetime::without_destroy(std::sync::Arc::downgrade(&db)), db)
    }};
}

#[cfg(all(test, unix, not(target_os = "wasi")))]
mod tests {
    use super::get_kaspa_tempdir;
    use std::{env, fs, os::unix::fs::PermissionsExt};

    #[test]
    fn temporary_directories_are_private_and_independent() {
        let root = fs::canonicalize(env::temp_dir()).unwrap();
        let first = get_kaspa_tempdir().unwrap();
        let second = get_kaspa_tempdir().unwrap();
        let path = first.path().to_owned();

        assert_eq!(fs::canonicalize(&path).unwrap().parent(), Some(root.as_path()));
        assert_ne!(first.path(), second.path());
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);

        first.close().unwrap();
        assert!(!path.exists());
        assert!(second.path().is_dir());
    }

    #[test]
    fn database_tempdir_is_private_and_directly_under_temp_root() {
        let dir = get_kaspa_tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap();
        assert_eq!(path.parent().unwrap(), std::env::temp_dir().canonicalize().unwrap());
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o077, 0);
        drop(dir);
        assert!(!path.exists());
    }
}

#[cfg(test)]
mod setup_tests {
    use crate::prelude::ConnBuilder;

    #[test]
    fn temporary_database_fd_reservation_failure_is_retryable() {
        let unavailable = kaspa_utils::fd_budget::limit().checked_add(1).expect("test requires a finite FD limit");
        let failed = crate::try_create_temp_db!(ConnBuilder::default().with_files_limit(unavailable));
        let error = failed.err().expect("the FD budget must reject the reservation");
        assert!(error.get_ref().unwrap().is::<kaspa_utils::fd_budget::Error>());

        let (lifetime, db) = crate::try_create_temp_db!(ConnBuilder::default().with_files_limit(10)).unwrap();
        db.put(b"retry", b"ok").unwrap();
        assert_eq!(db.get(b"retry").unwrap().unwrap(), b"ok");
        drop(db);
        drop(lifetime);
    }

    #[test]
    fn temporary_database_open_failure_is_returned_and_retryable() {
        // A fresh temporary directory cannot contain an existing RocksDB database.
        let failed = crate::try_create_temp_db!(ConnBuilder::default().with_files_limit(10).with_create_if_missing(false));
        let error = failed.err().expect("opening a missing database must fail");
        assert!(error.get_ref().unwrap().is::<rocksdb::Error>());

        let (lifetime, db) = crate::try_create_temp_db!(ConnBuilder::default().with_files_limit(10)).unwrap();
        db.put(b"retry", b"ok").unwrap();
        assert_eq!(db.get(b"retry").unwrap().unwrap(), b"ok");
        drop(db);
        drop(lifetime);
    }
}
