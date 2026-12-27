//!
//! Wallet data storage wrapper.
//!

use crate::imports::*;
use crate::storage::Encryptable;
use crate::storage::TransactionRecord;
use crate::storage::local::Payload;
use crate::storage::local::Storage;
use crate::storage::{AccountMetadata, Decrypted, Encrypted, Hint, PrvKeyData, PrvKeyDataId};
use workflow_store::fs;

/// Formats supported by this executable, not a claim about the version or resource cost of a particular file.
/// Readable container/payload versions start at zero. Only payloads in the PQ range can contain payment keys.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WalletStorageFormat {
    pub container_read_max: u32,
    pub container_write: u32,
    pub payload_read_max: u32,
    pub payload_write: u32,
    pub pq_payload_read_min: u32,
    pub payment_material_kind: u8,
    pub payment_material_version: u8,
    pub payment_suites: [u8; 2],
    pub write_suite_by_profile: std::collections::BTreeMap<&'static str, u8>,
    pub root_payment_suite: u8,
    pub payment_seed_bytes: usize,
    /// the PQ root derivation this release reads and writes (v1, docs/product/details/WALLET_PQ_ROOT_V1.md)
    pub root_derivation_version: u8,
    /// slots of that derivation's supported range, all of which a recovery retains
    pub root_slot_count: u32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct WalletStorage {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_hint: Option<Hint>,
    pub encryption_kind: EncryptionKind,
    pub payload: Encrypted,
    pub metadata: Vec<AccountMetadata>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transactions: Option<Encryptable<HashMap<AccountId, Vec<TransactionRecord>>>>,
}

impl WalletStorage {
    pub const STORAGE_MAGIC: u32 = 0x5753414b;
    pub const STORAGE_VERSION: u32 = 0;

    /// Derived from the same constants used by serialization and payment-key reconstruction. Adding support here
    /// must not infer a storage migration, another signing platform or capacity beyond the measured release scope.
    pub fn format() -> WalletStorageFormat {
        use kaspa_addresses::PaymentSuite;
        use kaspa_consensus_core::config::params::PqProfile;
        WalletStorageFormat {
            container_read_max: Self::STORAGE_VERSION,
            container_write: Self::STORAGE_VERSION,
            payload_read_max: Payload::STORAGE_VERSION,
            payload_write: Payload::STORAGE_VERSION,
            pq_payload_read_min: Payload::FIRST_PAYMENT_KEYS_VERSION,
            payment_material_kind: crate::storage::payment_keys::MATERIAL_ML_DSA_SEED,
            payment_material_version: kaspa_mldsa::PAYMENT_SEED_VERSION,
            payment_suites: [PaymentSuite::Mldsa44.suite_byte(), PaymentSuite::Mldsa87.suite_byte()],
            write_suite_by_profile: PqProfile::ALL
                .into_iter()
                .map(|profile| (profile.name(), profile.payment_suite().suite_byte()))
                .collect(),
            root_payment_suite: kaspa_mldsa::PAYMENT_SUITE,
            payment_seed_bytes: kaspa_mldsa::PAYMENT_SEED_LEN,
            root_derivation_version: kaspa_wallet_keys::pq_payment_derivation::PQ_ROOT_DERIVATION_VERSION,
            root_slot_count: kaspa_wallet_keys::pq_payment_derivation::PQ_ROOT_SLOT_COUNT,
        }
    }

    pub fn try_new(
        title: Option<String>,
        user_hint: Option<Hint>,
        secret: &Secret,
        encryption_kind: EncryptionKind,
        payload: Payload,
        metadata: Vec<AccountMetadata>,
    ) -> Result<Self> {
        let payload = Decrypted::new(payload).encrypt(secret, encryption_kind)?;
        Ok(Self { title, encryption_kind, payload, metadata, user_hint, transactions: None })
    }

    pub fn payload(&self, secret: &Secret) -> Result<Decrypted<Payload>> {
        self.payload.decrypt::<Payload>(secret).map_err(|err| match err {
            Error::Chacha20poly1305(e) => Error::WalletDecrypt(e),
            _ => err,
        })
    }

    pub async fn try_load(store: &Storage) -> Result<WalletStorage> {
        if fs::exists(store.filename()).await? {
            let bytes = fs::read(store.filename()).await?;
            Ok(BorshDeserialize::try_from_slice(bytes.as_slice())?)
        } else {
            let name = store.filename().file_name().unwrap().to_str().unwrap();
            Err(Error::NoWalletInStorage(name.to_string()))
        }
    }

    /// Writes the snapshot. On native targets the write is durable when this returns `Ok`: the snapshot is written to a
    /// temporary file in the same directory and synchronized, renamed over the wallet file, then the directory is
    /// synchronized (see [`durable`]). Until the rename the previous file is untouched. An error after the rename is
    /// [`Error::WalletStorageUncertain`]: the new snapshot may or may not be the one on disk.
    pub async fn try_store(&self, store: &Storage) -> Result<()> {
        store.ensure_dir().await?;

        cfg_if! {
            if #[cfg(target_arch = "wasm32")] {
                let serialized = borsh::to_vec(self)?;
                fs::write(store.filename(), serialized.as_slice()).await?;
            } else {
                durable::replace(store.filename(), |file| Ok(BorshSerialize::serialize(self, file)?))?;
            }
        }
        Ok(())
    }

    /// Obtain [`PrvKeyData`] using [`PrvKeyDataId`]
    pub async fn try_get_prv_key_data(&self, secret: &Secret, prv_key_data_id: &PrvKeyDataId) -> Result<Option<PrvKeyData>> {
        let payload = self.payload.decrypt::<Payload>(secret)?;
        let idx = payload.as_ref().prv_key_data.iter().position(|keydata| &keydata.id == prv_key_data_id);
        let keydata = idx.map(|idx| payload.as_ref().prv_key_data.get(idx).unwrap().clone());
        Ok(keydata)
    }

    pub fn replace_metadata(&mut self, metadata: Vec<AccountMetadata>) {
        self.metadata = metadata;
    }
}

/// Native durable replacement of the wallet file.
///
/// Assumes a local POSIX filesystem where `rename(2)` within one directory is atomic and `fsync(2)` of the file and of
/// its directory makes the data and the new directory entry durable (Linux ext4/xfs/btrfs). No guarantee is claimed
/// for network shares or other platforms; on macOS `fsync` does not flush the drive cache.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod durable {
    use crate::error::Error;
    use crate::result::Result;
    use std::fs::{File, OpenOptions};
    use std::io::{BufWriter, Write};
    use std::path::{Path, PathBuf};

    /// A write boundary, for interruption tests.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Stage {
        /// the temporary file is written and synchronized, the wallet file is untouched
        TempSynced,
        /// the wallet file has been replaced, the directory entry is not yet synchronized
        Renamed,
        /// the directory is synchronized; `replace` is about to return `Ok`
        DirSynced,
    }

    pub fn temp_path(path: &Path) -> PathBuf {
        use rand::RngCore;
        let mut nonce = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut nonce);
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{}.tmp", faster_hex::hex_string(&nonce)));
        path.with_file_name(name)
    }

    pub fn replace(path: &Path, write: impl FnOnce(&mut BufWriter<&File>) -> Result<()>) -> Result<()> {
        let temp = temp_path(path);
        let mut options = OpenOptions::new();
        // Exclusive creation refuses an existing file or symlink; never truncate/follow a planted path.
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            // the snapshot is encrypted, but its metadata and size are not for other local users
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        // If creation fails, this name is not ours and must not be removed in the error path.
        let file = options.open(&temp)?;
        let before_rename = (|| -> Result<()> {
            let mut writer = BufWriter::new(&file);
            write(&mut writer)?;
            writer.flush()?;
            drop(writer);
            file.sync_all()?;
            hook::at(Stage::TempSynced)
        })();
        if let Err(err) = before_rename {
            let _ = std::fs::remove_file(&temp);
            return Err(err);
        }
        if let Err(err) = std::fs::rename(&temp, path) {
            let _ = std::fs::remove_file(&temp);
            return Err(err.into());
        }
        let after_rename = (|| -> Result<()> {
            hook::at(Stage::Renamed)?;
            // Directory fsync is the Unix durability step for the new entry; Windows cannot open a directory this way
            // and is not a supported target of this guarantee.
            #[cfg(unix)]
            File::open(path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")))?.sync_all()?;
            hook::at(Stage::DirSynced)
        })();
        after_rename.map_err(|err| Error::WalletStorageUncertain(format!("{}: {err}", path.display())))
    }

    /// Publishes a new file at `path` and never replaces one, for a caller-chosen destination such as a backup.
    ///
    /// The content goes to a uniquely named temporary file in the same directory, created exclusively (so an existing
    /// file or symlink there is never opened, let alone followed) with mode 0600, and synchronized. It is then
    /// published by a hard link, which fails if `path` exists at that moment however recently it appeared, and the
    /// directory is synchronized. An error after the link means the file may exist: `WalletStorageUncertain`.
    pub fn publish_new(path: &Path, write: impl FnOnce(&mut BufWriter<&File>) -> Result<()>) -> Result<()> {
        use rand::RngCore;
        let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let name = path.file_name().ok_or_else(|| Error::custom(format!("{} has no file name", path.display())))?;
        let mut nonce = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut nonce);
        let temp = dir.join(format!(".{}.{}.tmp", name.to_string_lossy(), faster_hex::hex_string(&nonce)));
        publish_new_at(path, &temp, write)
    }

    /// Testable publication boundary. On exclusive-open failure the pre-existing temporary name is not ours,
    /// so it is deliberately left untouched.
    pub(super) fn publish_new_at(path: &Path, temp: &Path, write: impl FnOnce(&mut BufWriter<&File>) -> Result<()>) -> Result<()> {
        let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        // Keep this outside the cleanup closure: a failed create_new must never unlink somebody else's file.
        let file = options.open(temp)?;
        let before_link = (|| -> Result<()> {
            let mut writer = BufWriter::new(&file);
            write(&mut writer)?;
            writer.flush()?;
            drop(writer);
            file.sync_all()?;
            hook::at(Stage::TempSynced)?;
            std::fs::hard_link(temp, path).map_err(|err| match err.kind() {
                std::io::ErrorKind::AlreadyExists => {
                    Error::custom(format!("{} exists; a backup never overwrites a file", path.display()))
                }
                _ => err.into(),
            })
        })();
        if let Err(err) = before_link {
            let _ = std::fs::remove_file(temp);
            return Err(err);
        }
        let after_link = (|| -> Result<()> {
            std::fs::remove_file(temp)?;
            hook::at(Stage::Renamed)?;
            #[cfg(unix)]
            File::open(dir)?.sync_all()?;
            hook::at(Stage::DirSynced)
        })();
        after_link.map_err(|err| Error::WalletStorageUncertain(format!("{}: {err}", path.display())))
    }

    /// Test seam: fail, or abort the process, at a write boundary. A no-op outside tests.
    pub mod hook {
        use super::Stage;
        use crate::result::Result;

        #[cfg(not(test))]
        #[inline(always)]
        pub fn at(_stage: Stage) -> Result<()> {
            Ok(())
        }

        #[cfg(test)]
        std::thread_local! {
            static FAIL_AT: std::cell::Cell<Option<Stage>> = const { std::cell::Cell::new(None) };
        }

        /// Makes the next write on this thread fail at `stage`.
        #[cfg(test)]
        pub fn fail_at(stage: Option<Stage>) {
            FAIL_AT.with(|f| f.set(stage));
        }

        #[cfg(test)]
        pub fn at(stage: Stage) -> Result<()> {
            if std::env::var("KASPA_WALLET_TEST_ABORT_AT").ok().as_deref() == Some(format!("{stage:?}").as_str()) {
                std::process::abort();
            }
            if FAIL_AT.with(|f| f.get()) == Some(stage) {
                FAIL_AT.with(|f| f.set(None));
                return Err(crate::error::Error::Custom(format!("injected failure at {stage:?}")));
            }
            Ok(())
        }
    }
}

impl BorshSerialize for WalletStorage {
    fn serialize<W: std::io::Write>(&self, writer: &mut W) -> std::io::Result<()> {
        StorageHeader::new(Self::STORAGE_MAGIC, Self::STORAGE_VERSION).serialize(writer)?;
        BorshSerialize::serialize(&self.title, writer)?;
        BorshSerialize::serialize(&self.user_hint, writer)?;
        BorshSerialize::serialize(&self.encryption_kind, writer)?;
        BorshSerialize::serialize(&self.payload, writer)?;
        BorshSerialize::serialize(&self.metadata, writer)?;
        BorshSerialize::serialize(&self.transactions, writer)?;

        Ok(())
    }
}

impl BorshDeserialize for WalletStorage {
    fn deserialize_reader<R: std::io::Read>(reader: &mut R) -> IoResult<Self> {
        let StorageHeader { magic, version, .. } = StorageHeader::deserialize_reader(reader)?;

        if magic != Self::STORAGE_MAGIC {
            return Err(IoError::new(
                IoErrorKind::InvalidData,
                format!("This does not seem to be a kaspa wallet data file. Unknown file signature '0x{:x}'.", magic),
            ));
        }

        if version > Self::STORAGE_VERSION {
            return Err(IoError::new(
                IoErrorKind::InvalidData,
                format!(
                    "This wallet data was generated using a new version of the software. Please upgrade your software environment. Expected at most version '{}', encountered version '{}'",
                    Self::STORAGE_VERSION,
                    version
                ),
            ));
        }

        let title = BorshDeserialize::deserialize_reader(reader)?;
        let user_hint = BorshDeserialize::deserialize_reader(reader)?;
        let encryption_kind = BorshDeserialize::deserialize_reader(reader)?;
        let payload = BorshDeserialize::deserialize_reader(reader)?;
        let metadata = BorshDeserialize::deserialize_reader(reader)?;
        let transactions = BorshDeserialize::deserialize_reader(reader)?;

        Ok(Self { title, user_hint, encryption_kind, payload, metadata, transactions })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::*;

    #[cfg(not(target_arch = "wasm32"))]
    mod publish_new {
        use super::super::durable::{Stage, hook, publish_new, publish_new_at};
        use crate::result::Result;
        use std::io::Write;

        fn publish(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
            publish_new(path, |file| Ok(file.write_all(bytes)?))
        }

        fn leftovers(dir: &std::path::Path) -> Vec<String> {
            std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()
        }

        #[test]
        fn publishes_a_private_new_file_and_leaves_no_temporary() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("wallet.backup");
            publish(&path, b"backup").unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), b"backup");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
            }
            assert_eq!(leftovers(dir.path()), vec!["wallet.backup".to_string()]);
        }

        #[test]
        fn a_destination_that_appears_before_publication_is_never_overwritten() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("wallet.backup");
            // The destination appears after any earlier existence check, while the temporary is being written.
            let err = publish_new(&path, |file| {
                std::fs::write(&path, b"someone else's file").unwrap();
                Ok(file.write_all(b"backup")?)
            })
            .unwrap_err();
            assert!(err.to_string().contains("never overwrites"), "{err}");
            assert_eq!(std::fs::read(&path).unwrap(), b"someone else's file");
            assert_eq!(leftovers(dir.path()), vec!["wallet.backup".to_string()]);
        }

        #[cfg(unix)]
        #[test]
        fn a_planted_temporary_symlink_is_never_followed() {
            let dir = tempfile::tempdir().unwrap();
            let victim = dir.path().join("victim");
            std::fs::write(&victim, b"victim bytes").unwrap();
            let path = dir.path().join("wallet.backup");
            // The temporary name the replace helper would have used, and a dangling one to the destination itself.
            std::os::unix::fs::symlink(&victim, dir.path().join("wallet.backup.tmp")).unwrap();
            publish(&path, b"backup").unwrap();
            assert_eq!(std::fs::read(&victim).unwrap(), b"victim bytes");
            assert_eq!(std::fs::read(&path).unwrap(), b"backup");
            assert!(!std::fs::symlink_metadata(&path).unwrap().file_type().is_symlink());

            let linked = dir.path().join("linked.backup");
            std::os::unix::fs::symlink(&victim, &linked).unwrap();
            assert!(publish(&linked, b"backup").is_err());
            assert_eq!(std::fs::read(&victim).unwrap(), b"victim bytes");
        }

        #[cfg(unix)]
        #[test]
        fn a_preexisting_temporary_symlink_is_not_followed_or_removed() {
            let dir = tempfile::tempdir().unwrap();
            let victim = dir.path().join("victim");
            std::fs::write(&victim, b"victim bytes").unwrap();
            let path = dir.path().join("wallet.backup");
            let temp = dir.path().join(".wallet.backup.fixed.tmp");
            std::os::unix::fs::symlink(&victim, &temp).unwrap();

            let err = publish_new_at(&path, &temp, |file| Ok(file.write_all(b"backup")?)).unwrap_err();
            assert!(err.to_string().contains("File exists") || err.to_string().contains("file exists"), "{err}");
            assert!(std::fs::symlink_metadata(&temp).unwrap().file_type().is_symlink());
            assert_eq!(std::fs::read(&victim).unwrap(), b"victim bytes");
            assert!(!path.exists());
        }

        #[test]
        fn a_preexisting_regular_temporary_is_neither_overwritten_nor_removed() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("wallet.backup");
            let temp = dir.path().join(".wallet.backup.fixed.tmp");
            std::fs::write(&temp, b"someone else's temporary").unwrap();
            #[cfg(unix)]
            let mode = {
                use std::os::unix::fs::PermissionsExt;
                std::fs::metadata(&temp).unwrap().permissions().mode()
            };

            let mut written = false;
            let err = publish_new_at(&path, &temp, |file| {
                written = true;
                Ok(file.write_all(b"backup")?)
            })
            .unwrap_err();
            assert!(err.to_string().contains("File exists") || err.to_string().contains("file exists"), "{err}");
            assert!(!written, "nothing is written once the exclusive create fails");
            assert_eq!(std::fs::read(&temp).unwrap(), b"someone else's temporary", "its bytes are untouched");
            assert!(std::fs::symlink_metadata(&temp).unwrap().file_type().is_file());
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(std::fs::metadata(&temp).unwrap().permissions().mode(), mode, "its mode is untouched");
            }
            assert!(!path.exists(), "nothing is published");
            assert_eq!(
                leftovers(dir.path()),
                vec![".wallet.backup.fixed.tmp".to_string()],
                "the cleanup never removes a file it did not create"
            );
        }

        #[test]
        fn a_failure_before_publication_leaves_nothing() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("wallet.backup");
            hook::fail_at(Some(Stage::TempSynced));
            assert!(publish(&path, b"backup").is_err());
            assert!(leftovers(dir.path()).is_empty());
        }

        #[test]
        fn a_failure_after_publication_is_uncertain() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("wallet.backup");
            hook::fail_at(Some(Stage::Renamed));
            let err = publish(&path, b"backup").unwrap_err();
            assert!(matches!(err, crate::error::Error::WalletStorageUncertain(_)), "{err}");
            assert_eq!(std::fs::read(&path).unwrap(), b"backup");
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    mod durable_replace {
        use super::super::durable::{replace, temp_path};
        use std::io::Write;

        #[cfg(unix)]
        #[test]
        fn replace_uses_exclusive_random_temp_and_never_follows_legacy_symlink() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("wallet.dat");
            let victim = dir.path().join("victim");
            let legacy = dir.path().join("wallet.dat.tmp");
            std::fs::write(&path, b"old wallet").unwrap();
            std::fs::write(&victim, b"victim bytes").unwrap();
            std::os::unix::fs::symlink(&victim, &legacy).unwrap();

            assert_ne!(temp_path(&path), temp_path(&path), "each replacement gets a fresh unpredictable name");
            replace(&path, |file| Ok(file.write_all(b"new wallet")?)).unwrap();

            assert_eq!(std::fs::read(&path).unwrap(), b"new wallet");
            assert_eq!(std::fs::read(&victim).unwrap(), b"victim bytes");
            assert!(std::fs::symlink_metadata(&legacy).unwrap().file_type().is_symlink());
        }
    }

    #[test]
    fn test_storage_wallet_storage() -> Result<()> {
        let storable_in = WalletStorage::try_new(
            Some("title".to_string()),
            Some(Hint::new("hint".to_string())),
            &Secret::from("secret"),
            EncryptionKind::XChaCha20Poly1305,
            Payload::new(vec![], vec![], vec![]),
            vec![],
        )?;
        let guard = StorageGuard::new(&storable_in);
        let _storable_out = guard.validate()?;

        Ok(())
    }
}
