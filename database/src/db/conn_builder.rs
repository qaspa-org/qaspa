use super::rocksdb_preset::RocksDbPreset;
use crate::db::DB;
use kaspa_utils::fd_budget::FDGuard;
use rocksdb::{BlockBasedOptions, DBWithThreadMode, DEFAULT_COLUMN_FAMILY_NAME, MultiThreaded, Options};
use std::{collections::BTreeMap, io, path::PathBuf, sync::Arc};

type RocksDb = DBWithThreadMode<MultiThreaded>;
type ConfigureFamily = fn(&mut Options, &mut BlockBasedOptions);

#[derive(Debug, thiserror::Error)]
pub enum DbOpenError {
    #[error(transparent)]
    FdBudget(#[from] kaspa_utils::fd_budget::Error),
    #[error("database directory setup failed: {0}")]
    Directory(#[from] io::Error),
    #[error("database open failed: {0}")]
    Open(#[from] rocksdb::Error),
}

impl From<DbOpenError> for io::Error {
    fn from(error: DbOpenError) -> Self {
        match error {
            DbOpenError::Directory(err) => err,
            DbOpenError::FdBudget(err) => io::Error::other(err),
            DbOpenError::Open(err) => io::Error::other(err),
        }
    }
}

#[derive(Debug, Default)]
struct ColumnFamilies {
    // Discovered families without an explicit callback inherit the preset.
    named: BTreeMap<String, Option<ConfigureFamily>>,
    discover: bool,
    create_missing: bool,
}

#[derive(Debug)]
pub struct Unspecified;

#[derive(Debug)]
pub struct ConnBuilder<Path, const STATS_ENABLED: bool, StatsPeriod, FDLimit> {
    db_path: Path,
    create_if_missing: bool,
    parallelism: usize,
    files_limit: FDLimit,
    mem_budget: usize,
    stats_period: StatsPeriod,
    preset: RocksDbPreset,
    wal_dir: Option<PathBuf>,
    cache_budget: Option<usize>,
    column_families: ColumnFamilies,
}

impl Default for ConnBuilder<Unspecified, false, Unspecified, Unspecified> {
    fn default() -> Self {
        ConnBuilder {
            db_path: Unspecified,
            create_if_missing: true,
            parallelism: 1,
            mem_budget: 64 * 1024 * 1024,
            stats_period: Unspecified,
            files_limit: Unspecified,
            preset: RocksDbPreset::Default,
            wal_dir: None,
            cache_budget: None,
            column_families: ColumnFamilies::default(),
        }
    }
}

impl<Path, const STATS_ENABLED: bool, StatsPeriod, FDLimit> ConnBuilder<Path, STATS_ENABLED, StatsPeriod, FDLimit> {
    pub fn with_db_path(self, db_path: PathBuf) -> ConnBuilder<PathBuf, STATS_ENABLED, StatsPeriod, FDLimit> {
        ConnBuilder {
            db_path,
            files_limit: self.files_limit,
            create_if_missing: self.create_if_missing,
            parallelism: self.parallelism,
            mem_budget: self.mem_budget,
            stats_period: self.stats_period,
            preset: self.preset,
            wal_dir: self.wal_dir,
            cache_budget: self.cache_budget,
            column_families: self.column_families,
        }
    }
    pub fn with_create_if_missing(self, create_if_missing: bool) -> ConnBuilder<Path, STATS_ENABLED, StatsPeriod, FDLimit> {
        ConnBuilder { create_if_missing, ..self }
    }
    pub fn with_parallelism(self, parallelism: impl Into<usize>) -> ConnBuilder<Path, STATS_ENABLED, StatsPeriod, FDLimit> {
        ConnBuilder { parallelism: parallelism.into(), ..self }
    }
    pub fn with_mem_budget(self, mem_budget: impl Into<usize>) -> ConnBuilder<Path, STATS_ENABLED, StatsPeriod, FDLimit> {
        ConnBuilder { mem_budget: mem_budget.into(), ..self }
    }
    pub fn with_files_limit(self, files_limit: impl Into<i32>) -> ConnBuilder<Path, STATS_ENABLED, StatsPeriod, i32> {
        ConnBuilder {
            db_path: self.db_path,
            files_limit: files_limit.into(),
            create_if_missing: self.create_if_missing,
            parallelism: self.parallelism,
            mem_budget: self.mem_budget,
            stats_period: self.stats_period,
            preset: self.preset,
            wal_dir: self.wal_dir,
            cache_budget: self.cache_budget,
            column_families: self.column_families,
        }
    }
    pub fn with_preset(self, preset: RocksDbPreset) -> ConnBuilder<Path, STATS_ENABLED, StatsPeriod, FDLimit> {
        ConnBuilder { preset, ..self }
    }
    pub fn with_wal_dir(self, wal_dir: Option<PathBuf>) -> ConnBuilder<Path, STATS_ENABLED, StatsPeriod, FDLimit> {
        ConnBuilder { wal_dir, ..self }
    }
    pub fn with_cache_budget(self, cache_budget: Option<usize>) -> ConnBuilder<Path, STATS_ENABLED, StatsPeriod, FDLimit> {
        ConnBuilder { cache_budget, ..self }
    }

    /// Require a named family on writable opens. Its options start from the DB preset.
    /// Register it on each open since RocksDB discovery provides only the family names.
    pub fn with_column_family(mut self, name: &str, configure: fn(&mut Options, &mut BlockBasedOptions)) -> Self {
        assert_ne!(name, DEFAULT_COLUMN_FAMILY_NAME);
        self.column_families.named.insert(name.to_owned(), Some(configure));
        self
    }

    /// Discover all families when opening an existing database for writing.
    /// Explicitly registered options take precedence. Discovery errors propagate.
    pub fn with_column_family_discovery(mut self) -> Self {
        self.column_families.discover = true;
        self
    }

    /// Allow creation of registered families during initialization or an explicit upgrade.
    /// Independent of whether RocksDB may create the database itself.
    pub fn with_create_missing_column_families(mut self, create: bool) -> Self {
        self.column_families.create_missing = create;
        self
    }
}

impl<Path, FDLimit> ConnBuilder<Path, false, Unspecified, FDLimit> {
    pub fn enable_stats(self) -> ConnBuilder<Path, true, Unspecified, FDLimit> {
        ConnBuilder {
            db_path: self.db_path,
            create_if_missing: self.create_if_missing,
            parallelism: self.parallelism,
            files_limit: self.files_limit,
            mem_budget: self.mem_budget,
            stats_period: self.stats_period,
            preset: self.preset,
            wal_dir: self.wal_dir,
            cache_budget: self.cache_budget,
            column_families: self.column_families,
        }
    }
}

impl<Path, StatsPeriod, FDLimit> ConnBuilder<Path, true, StatsPeriod, FDLimit> {
    pub fn disable_stats(self) -> ConnBuilder<Path, false, Unspecified, FDLimit> {
        ConnBuilder {
            db_path: self.db_path,
            create_if_missing: self.create_if_missing,
            parallelism: self.parallelism,
            files_limit: self.files_limit,
            mem_budget: self.mem_budget,
            stats_period: Unspecified,
            preset: self.preset,
            wal_dir: self.wal_dir,
            cache_budget: self.cache_budget,
            column_families: self.column_families,
        }
    }
    pub fn with_stats_period(self, stats_period: impl Into<u32>) -> ConnBuilder<Path, true, u32, FDLimit> {
        ConnBuilder {
            db_path: self.db_path,
            create_if_missing: self.create_if_missing,
            parallelism: self.parallelism,
            files_limit: self.files_limit,
            mem_budget: self.mem_budget,
            stats_period: stats_period.into(),
            preset: self.preset,
            wal_dir: self.wal_dir,
            cache_budget: self.cache_budget,
            column_families: self.column_families,
        }
    }
}

impl<const STATS_ENABLED: bool, StatsPeriod> ConnBuilder<PathBuf, STATS_ENABLED, StatsPeriod, i32> {
    fn open(self, readonly: bool, stats_period: Option<u32>) -> Result<Arc<DB>, DbOpenError> {
        let mut opts = Options::default();
        let guard: FDGuard = kaspa_utils::fd_budget::acquire_guard(self.files_limit)?;
        opts.set_max_open_files(self.files_limit);
        let create = self.create_if_missing && !readonly && !self.column_families.discover;
        opts.create_if_missing(create);
        if !create {
            // The binding may mkdir even for a read-only open. Do not change the filesystem on a probe.
            std::fs::metadata(&self.db_path)?;
        }
        if STATS_ENABLED {
            opts.enable_statistics();
            if let Some(period) = stats_period {
                opts.set_report_bg_io_stats(true);
                opts.set_stats_dump_period_sec(period);
            }
        }
        // Configure WAL directory if specified (for RAM cache / tmpfs)
        // Auto-generate unique subdirectory from database path to avoid conflicts
        if let Some(ref wal_base) = self.wal_dir {
            use std::hash::{Hash, Hasher};

            let db_name = self.db_path.file_name().and_then(|n| n.to_str()).unwrap_or("db");
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            self.db_path.to_string_lossy().hash(&mut hasher);

            let wal_subdir = wal_base.join(format!("{}-{:016x}", db_name, hasher.finish()));

            if !readonly {
                std::fs::create_dir_all(&wal_subdir)?;
            }
            opts.set_wal_dir(&wal_subdir);
        }
        let path = &self.db_path;
        let mut families = self.column_families.named;
        if self.column_families.discover {
            for name in RocksDb::list_cf(&opts, path)? {
                if name != DEFAULT_COLUMN_FAMILY_NAME {
                    families.entry(name).or_default();
                }
            }
        }

        if families.is_empty() {
            self.preset.apply_to_options(&mut opts, self.parallelism, self.mem_budget, self.cache_budget);
            let db = if readonly { RocksDb::open_for_read_only(&opts, path, false)? } else { RocksDb::open(&opts, path)? };
            return Ok(Arc::new(DB::new(db, guard)));
        }

        // Otherwise the binding inserts the default family with stock options.
        families.insert(DEFAULT_COLUMN_FAMILY_NAME.to_owned(), None);
        opts.create_missing_column_families(!readonly && self.column_families.create_missing);
        self.preset.apply_base_options(&mut opts, self.parallelism, self.mem_budget);
        let cache = self.preset.block_cache(self.cache_budget);
        let descriptors = families.into_iter().map(|(name, configure)| {
            let mut family = opts.clone();
            let mut table = self.preset.block_options(&cache);
            if let Some(configure) = configure {
                configure(&mut family, &mut table);
            }
            family.set_block_based_table_factory(&table);
            (name, family)
        });
        let db = if readonly {
            RocksDb::open_cf_with_opts_for_read_only(&opts, path, descriptors, false)?
        } else {
            RocksDb::open_cf_descriptors(
                &opts,
                path,
                descriptors.map(|(name, options)| rocksdb::ColumnFamilyDescriptor::new(name, options)),
            )?
        };
        Ok(Arc::new(DB::new(db, guard)))
    }
}

impl<const STATS_ENABLED: bool> ConnBuilder<PathBuf, STATS_ENABLED, Unspecified, i32> {
    pub fn build(self) -> Result<Arc<DB>, DbOpenError> {
        self.try_build()
    }

    pub fn try_build(self) -> Result<Arc<DB>, DbOpenError> {
        self.open(false, None)
    }
}

impl ConnBuilder<PathBuf, false, Unspecified, i32> {
    pub fn build_readonly(self) -> Result<Arc<DB>, DbOpenError> {
        self.open(true, None)
    }
}

impl ConnBuilder<PathBuf, true, u32, i32> {
    pub fn build(self) -> Result<Arc<DB>, DbOpenError> {
        self.try_build()
    }

    pub fn try_build(self) -> Result<Arc<DB>, DbOpenError> {
        let period = self.stats_period;
        self.open(false, Some(period))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::get_kaspa_tempdir;

    fn configure_markers(_: &mut Options, table: &mut BlockBasedOptions) {
        table.set_bloom_filter(10.0, false);
    }

    #[test]
    fn all_statistics_modes_return_database_open_errors() {
        let root = tempfile::tempdir().unwrap();
        let missing = root.path().join("missing");
        macro_rules! check_open_error {
            ($builder:expr) => {
                let error = $builder
                    .with_db_path(missing.clone())
                    .with_files_limit(10)
                    .with_create_if_missing(false)
                    .build()
                    .err()
                    .expect("a missing database must fail to open");
                assert!(matches!(error, DbOpenError::Directory(ref e) if e.kind() == io::ErrorKind::NotFound));
                assert!(!missing.exists());
                let error = $builder
                    .with_db_path(root.path().to_owned())
                    .with_files_limit(10)
                    .with_create_if_missing(false)
                    .build()
                    .err()
                    .expect("an empty directory has no database");
                assert!(matches!(error, DbOpenError::Open(_)));
            };
        }
        check_open_error!(ConnBuilder::default());
        check_open_error!(ConnBuilder::default().enable_stats());
        check_open_error!(ConnBuilder::default().enable_stats().with_stats_period(60u32));

        // Retrying the same path with creation enabled succeeds after each failed open released its guard.
        let db = ConnBuilder::default().with_db_path(missing).with_files_limit(10).build().unwrap();
        db.put(b"retry", b"ok").unwrap();
    }

    #[test]
    fn wal_directory_failure_is_returned_before_database_open() {
        let root = tempfile::tempdir().unwrap();
        let wal_file = root.path().join("wal-file");
        std::fs::write(&wal_file, b"occupied").unwrap();
        let path = root.path().join("database");
        let error = ConnBuilder::default()
            .with_db_path(path.clone())
            .with_files_limit(10)
            .with_wal_dir(Some(wal_file.clone()))
            .build()
            .err()
            .expect("a file cannot be used as the WAL directory");
        assert!(matches!(error, DbOpenError::Directory(_)));
        assert!(!path.exists());
        assert_eq!(std::fs::read(wal_file).unwrap(), b"occupied");
    }

    #[test]
    fn reopen_column_families() {
        let dir = get_kaspa_tempdir().unwrap();
        let builder = || ConnBuilder::default().with_db_path(dir.path().to_owned()).with_files_limit(10);
        let registered = || builder().with_column_family("markers", configure_markers);
        let discover = || builder().with_column_family_discovery();
        {
            let db = registered().with_create_missing_column_families(true).try_build().unwrap();
            let markers = db.cf_handle("markers").unwrap();
            db.put(b"k", b"default").unwrap();
            db.put_cf(&markers, b"k", b"marker").unwrap();
        }

        // A read-only probe needs only the default family.
        let db = builder().build_readonly().unwrap();
        assert_eq!(db.get(b"k").unwrap().unwrap(), b"default");
        drop(db);

        // Ordinary writable opens require the caller to name all families or opt into discovery.
        assert!(matches!(builder().try_build(), Err(DbOpenError::Open(_))));
        let check = |db: Arc<DB>| {
            let markers = db.cf_handle("markers").unwrap();
            assert_eq!(db.get(b"k").unwrap().unwrap(), b"default");
            assert_eq!(db.get_cf(&markers, b"k").unwrap().unwrap(), b"marker");
        };
        check(registered().build_readonly().unwrap());
        check(registered().with_create_if_missing(false).try_build().unwrap());
        check(discover().try_build().unwrap());
        check(discover().enable_stats().try_build().unwrap());
        check(discover().enable_stats().with_stats_period(60u32).try_build().unwrap());
    }

    #[test]
    fn discovery_requires_an_existing_database() {
        let dir = get_kaspa_tempdir().unwrap();
        let builder = || ConnBuilder::default().with_db_path(dir.path().to_owned()).with_files_limit(10);
        assert!(matches!(builder().with_column_family_discovery().try_build(), Err(DbOpenError::Open(_))));
        assert!(builder().with_create_if_missing(false).try_build().is_err());

        builder().try_build().unwrap().put(b"k", b"v").unwrap();
        let db = builder().with_column_family_discovery().try_build().unwrap();
        assert_eq!(db.get(b"k").unwrap().unwrap(), b"v");
    }

    #[test]
    fn shared_cache_matches_rocksdb_default_capacity() {
        // With one column family, RocksDB chooses the default cache size. Sharing one cache
        // across families requires an explicit size. Compare it with the linked RocksDB's
        // default so a dependency upgrade can't silently change the memory budget.
        let dir = get_kaspa_tempdir().unwrap();
        let db = RocksDb::open_default(dir.path()).unwrap();
        let implicit = db.property_int_value(rocksdb::properties::BLOCK_CACHE_CAPACITY).unwrap().unwrap();
        drop(db);

        let db = ConnBuilder::default()
            .with_db_path(dir.path().to_owned())
            .with_files_limit(10)
            .with_column_family("markers", configure_markers)
            .with_create_missing_column_families(true)
            .try_build()
            .unwrap();
        for name in [DEFAULT_COLUMN_FAMILY_NAME, "markers"] {
            let cf = db.cf_handle(name).unwrap();
            let capacity = db.property_int_value_cf(&cf, rocksdb::properties::BLOCK_CACHE_CAPACITY).unwrap();
            assert_eq!(
                capacity,
                Some(implicit),
                "Shared cache capacity for '{name}' differs from RocksDB's default. \
                 If the default changed, update the Self::Default arm in RocksDbPreset::block_cache."
            );
        }
    }

    #[test]
    fn both_families_use_the_configured_cache_budget() {
        const BUDGET: usize = 8 * 1024 * 1024;
        for preset in [RocksDbPreset::Default, RocksDbPreset::Hdd] {
            let dir = get_kaspa_tempdir().unwrap();
            let db = ConnBuilder::default()
                .with_db_path(dir.path().to_owned())
                .with_files_limit(10)
                .with_preset(preset)
                .with_cache_budget(Some(BUDGET))
                .with_column_family("markers", configure_markers)
                .with_create_missing_column_families(true)
                .try_build()
                .unwrap();
            for name in [DEFAULT_COLUMN_FAMILY_NAME, "markers"] {
                let cf = db.cf_handle(name).unwrap();
                let capacity = db.property_int_value_cf(&cf, rocksdb::properties::BLOCK_CACHE_CAPACITY).unwrap();
                assert_eq!(capacity, Some(BUDGET as u64), "{preset} {name}");
            }
        }
    }

    #[test]
    fn adding_a_family_requires_an_explicit_upgrade() {
        let dir = get_kaspa_tempdir().unwrap();
        let builder = || ConnBuilder::default().with_db_path(dir.path().to_owned()).with_files_limit(10);
        builder().try_build().unwrap().put(b"k", b"legacy").unwrap();

        let registered = || builder().with_create_if_missing(false).with_column_family("markers", configure_markers);
        assert!(matches!(registered().try_build(), Err(DbOpenError::Open(_))));
        assert!(builder().try_build().unwrap().cf_handle("markers").is_none());

        let db = registered().with_create_missing_column_families(true).try_build().unwrap();
        assert_eq!(db.get(b"k").unwrap().unwrap(), b"legacy");
        assert!(db.cf_handle("markers").is_some());
        drop(db);
        assert!(registered().try_build().unwrap().cf_handle("markers").is_some());
    }

    #[test]
    fn probes_never_create_database_family_or_wal() {
        let dir = get_kaspa_tempdir().unwrap();
        let path = dir.path().join("db");
        let wal = dir.path().join("wal");
        let builder = || ConnBuilder::default().with_db_path(path.clone()).with_files_limit(10);
        assert!(builder().with_wal_dir(Some(wal.clone())).build_readonly().is_err());
        assert!(!path.exists() && !wal.exists());
        builder().try_build().unwrap().put(b"a", b"b").unwrap();
        let probe = builder().with_column_family("markers", configure_markers).with_create_missing_column_families(true);
        assert!(matches!(probe.build_readonly(), Err(DbOpenError::Open(_))));
        assert_eq!(builder().try_build().unwrap().get(b"a").unwrap().unwrap(), b"b");
        std::fs::write(&wal, b"not a directory").unwrap();
        assert!(matches!(builder().with_wal_dir(Some(wal.clone())).try_build(), Err(DbOpenError::Directory(_))));
    }

    #[test]
    fn wal_names_include_the_database_path() {
        let dir = get_kaspa_tempdir().unwrap();
        let wal = dir.path().join("wal");
        for path in ["a/db", "b/db"] {
            ConnBuilder::default()
                .with_db_path(dir.path().join(path))
                .with_files_limit(10)
                .with_wal_dir(Some(wal.clone()))
                .try_build()
                .unwrap()
                .put(b"k", b"v")
                .unwrap();
        }
        assert_eq!(std::fs::read_dir(wal).unwrap().count(), 2);
    }
}
