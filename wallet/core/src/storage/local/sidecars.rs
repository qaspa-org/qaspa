//! Recoverable auxiliary-file updates under the profile writer.

use super::{Storage, WalletStorage};
use crate::encryption::{Encrypted, sha256_hash};
use crate::imports::*;
use std::path::{Path, PathBuf};
use workflow_store::fs;

#[derive(BorshSerialize, BorshDeserialize)]
pub(super) struct Rotation {
    // The encrypted main payload changes on each write. It tells recovery which side of
    // the commit the profile reached, even if the password itself did not change.
    wallet_id: Vec<u8>,
    files: Vec<(String, Vec<u8>)>,
}

fn paths(storage: &Storage) -> (PathBuf, PathBuf) {
    let root = StorageDescriptor::Internal(storage.filename_as_string()).data_root().unwrap();
    let mut journal = storage.filename().as_os_str().to_os_string();
    journal.push(".sidecar-rotation");
    (PathBuf::from(root), PathBuf::from(journal))
}

fn key_file(name: &str) -> bool {
    name.strip_suffix(".keys").is_some_and(|id| id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn valid_path(relative: &str) -> bool {
    let parts = relative.split('/').collect::<Vec<_>>();
    match parts.as_slice() {
        [kind, network, name] if network.parse::<NetworkId>().is_ok() => match *kind {
            "stealth" => key_file(name),
            "delegations" => *name == "delegations.dlgt",
            _ => false,
        },
        _ => false,
    }
}

// Reject links on native profiles so the migration doesn't rewrite another profile's files.
#[cfg(not(target_arch = "wasm32"))]
fn check_path(path: &Path, file: bool) -> Result<bool> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if if file { metadata.is_file() } else { metadata.is_dir() } => Ok(true),
        Ok(_) => Err(Error::custom(format!("unexpected sidecar path: {}", path.display()))),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err.into()),
    }
}

#[cfg(target_arch = "wasm32")]
fn check_path(path: &Path, _file: bool) -> Result<bool> {
    Ok(fs::exists_sync(path)?)
}

pub(super) async fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    if browser_storage() {
        fs::write(path, bytes).await?;
        return Ok(());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::io::Write;
        super::wallet::durable::replace(path, |file| Ok(file.write_all(bytes)?))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let mut staged = path.as_os_str().to_os_string();
        staged.push(format!(".{:032x}.rotation-tmp", rand::random::<u128>()));
        let staged = PathBuf::from(staged);
        let result = async {
            fs::write(&staged, bytes).await?;
            fs::rename(staged.as_path(), path).await?;
            Ok(())
        }
        .await;
        if result.is_err() {
            let _ = fs::remove(&staged).await;
        }
        result
    }
}

fn sync_wallet_dir(storage: &Storage) -> Result<()> {
    #[cfg(unix)]
    std::fs::File::open(storage.filename().parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")))?.sync_all()?;
    let _ = storage;
    Ok(())
}

fn browser_storage() -> bool {
    cfg!(target_arch = "wasm32") && !(workflow_core::runtime::is_node() || workflow_core::runtime::is_nw())
}

impl Rotation {
    pub(super) async fn delegation_update(storage: &Storage, network: NetworkId, bytes: Vec<u8>) -> Result<Self> {
        let (root, _) = paths(storage);
        let parent = root.join("delegations").join(network.to_string());
        if browser_storage() {
            fs::create_dir_all(&parent).await?;
        } else {
            for dir in [&root, &root.join("delegations"), &parent] {
                if !check_path(dir, false)? {
                    fs::create_dir_all(dir).await?;
                }
            }
        }
        Ok(Self { wallet_id: Vec::new(), files: vec![(format!("delegations/{network}/delegations.dlgt"), bytes)] })
    }

    pub(super) async fn prepare(storage: &Storage, old: &Secret, new: &Secret) -> Result<Option<Self>> {
        let (root, _) = paths(storage);
        if browser_storage() {
            // workflow-store 0.18 uses the basename as the storage key. There is no
            // reliable way to attribute these legacy keys (especially delegations) to a wallet.
            if fs::readdir(root, false)
                .await?
                .iter()
                .any(|entry| key_file(entry.file_name()) || entry.file_name() == "delegations.dlgt")
            {
                return Err(Error::custom(
                    "cannot rotate browser wallet password while legacy sidecar keys have unknown wallet ownership",
                ));
            }
            return Ok(None);
        }
        if !check_path(&root, false)? {
            return Ok(None);
        }

        let mut files = Vec::new();
        for kind in ["stealth", "delegations"] {
            let dir = root.join(kind);
            if !check_path(&dir, false)? {
                continue;
            }
            for entry in fs::readdir(dir.clone(), false).await? {
                let network = entry.file_name();
                if network.parse::<NetworkId>().is_err() {
                    continue;
                }
                let dir = dir.join(network);
                if !check_path(&dir, false)? {
                    continue;
                }
                for entry in fs::readdir(dir.clone(), false).await? {
                    let relative = format!("{kind}/{network}/{}", entry.file_name());
                    if !valid_path(&relative) {
                        continue;
                    }
                    let path = root.join(&relative);
                    if !check_path(&path, true)? {
                        continue;
                    }
                    let bytes = fs::read(&path).await?;
                    // Payment-protected caches use a stable scan/payment secret, independent of the wallet password.
                    if kind == "stealth" && bytes.starts_with(crate::storage::ephemeral_keys::PAYMENT_PROTECTED_V1) {
                        continue;
                    }
                    let encrypted = Encrypted::try_from_slice(&bytes)?;
                    let rekeyed = encrypted
                        .reencrypt(old, new)
                        .map_err(|err| Error::custom(format!("cannot rotate sidecar {}: {err}", path.display())))?;
                    files.push((relative, borsh::to_vec(&rekeyed)?));
                }
            }
        }
        Ok((!files.is_empty()).then_some(Self { wallet_id: Vec::new(), files }))
    }

    pub(super) async fn stage(&mut self, storage: &Storage, wallet: &WalletStorage) -> Result<()> {
        self.wallet_id = Self::wallet_id(wallet)?;
        replace(&paths(storage).1, &borsh::to_vec(self)?).await
    }

    fn wallet_id(wallet: &WalletStorage) -> Result<Vec<u8>> {
        Ok(sha256_hash(&borsh::to_vec(&wallet.payload)?).as_ref().to_vec())
    }

    pub(super) async fn finish(&self, storage: &Storage) -> Result<()> {
        let (root, _) = paths(storage);
        for (relative, bytes) in &self.files {
            if !valid_path(relative) {
                return Err(Error::custom("invalid sidecar rotation path"));
            }
            let path = root.join(relative);
            if !browser_storage() {
                for parent in path.ancestors().skip(1).take(3) {
                    if !check_path(parent, false)? {
                        return Err(Error::custom("sidecar rotation directory is missing"));
                    }
                }
                check_path(&path, true)?;
            }
            replace(&path, bytes).await?;
        }
        Self::discard(storage).await
    }

    pub(super) async fn discard(storage: &Storage) -> Result<()> {
        // Persist the removal before allowing fresh sidecar saves. Replaying a stale journal
        // could otherwise overwrite entries saved since the rotation.
        fs::remove(&paths(storage).1).await?;
        sync_wallet_dir(storage)
    }

    pub(super) async fn recover(storage: &Storage, wallet: &WalletStorage) -> Result<()> {
        // Make any prior wallet rename or journal removal durable before replay or fresh writes.
        sync_wallet_dir(storage)?;
        let (_, journal) = paths(storage);
        if check_path(&journal, true)? {
            let rotation = Self::try_from_slice(&fs::read(&journal).await?)?;
            if rotation.wallet_id == Self::wallet_id(wallet)? {
                rotation.finish(storage).await?;
            } else {
                Self::discard(storage).await?;
            }
        }
        Ok(())
    }
}
