//! Chain, genesis and admission-contract binding of the PQ node directory.

use kaspa_consensus_core::{config::params::Params, constants::PQ_PAYMENT_CONTRACT_VERSION};
use kaspa_hashes::Hash;
use std::{
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Write},
    path::Path,
};

const MARKER: &str = "pq-profile";

pub(crate) fn identity(params: &Params) -> Option<String> {
    params.pq_chain_id.map(|chain| {
        format!(
            "chain-id={}\ngenesis-hash={}\npayment-version={PQ_PAYMENT_CONTRACT_VERSION}\n",
            Hash::from_bytes(chain),
            params.genesis.hash
        )
    })
}

/// Read-only, including on mismatch. Run before logging, reset or writable DB opens.
/// Returns whether the matching marker already exists.
pub(crate) fn check(directory: &Path, expected: Option<&str>) -> io::Result<bool> {
    let marker = directory.join(MARKER);
    match fs::symlink_metadata(&marker) {
        Ok(metadata) => {
            let Some(expected) = expected else {
                return Err(io::Error::new(ErrorKind::InvalidData, "PQ profile directory cannot be opened by a legacy profile"));
            };
            if !metadata.file_type().is_file() || metadata.len() != expected.len() as u64 || fs::read(&marker)? != expected.as_bytes()
            {
                return Err(io::Error::new(ErrorKind::InvalidData, "PQ directory identity, genesis or payment contract mismatch"));
            }
            Ok(true)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            if expected.is_some() {
                match fs::read_dir(directory) {
                    Ok(mut entries) => {
                        if entries.next().transpose()?.is_some() {
                            return Err(io::Error::new(
                                ErrorKind::InvalidData,
                                "existing PQ data directory has no identity marker; preserve it and select a fresh directory",
                            ));
                        }
                    }
                    Err(error) if error.kind() == ErrorKind::NotFound => {}
                    Err(error) => return Err(error),
                }
            }
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

/// Initialize only a fresh directory. Never replace or repair an existing marker.
pub(crate) fn initialize(directory: &Path, expected: Option<&str>) -> io::Result<()> {
    if check(directory, expected)? {
        return Ok(());
    }
    let Some(expected) = expected else { return Ok(()) };
    fs::create_dir_all(directory)?;
    // Recheck after creating parents, including a concurrent starter's marker.
    if check(directory, Some(expected))? {
        return Ok(());
    }
    match OpenOptions::new().write(true).create_new(true).open(directory.join(MARKER)) {
        Ok(mut marker) => {
            marker.write_all(expected.as_bytes())?;
            marker.sync_all()?;
            #[cfg(unix)]
            fs::File::open(directory)?.sync_all()?;
            Ok(())
        }
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            if check(directory, Some(expected))? {
                Ok(())
            } else {
                Err(io::Error::new(ErrorKind::InvalidData, "PQ directory identity changed during initialization"))
            }
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::config::params::pq_devnet_params;

    #[test]
    fn fresh_profile_reopens_without_rewriting_marker_or_existing_data() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().join("datadir");
        let expected = identity(&pq_devnet_params()).unwrap();
        assert!(!check(&directory, Some(&expected)).unwrap());
        assert!(!directory.exists(), "read-only check must not create a directory");
        initialize(&directory, Some(&expected)).unwrap();
        let marker = directory.join(MARKER);
        let modified = fs::metadata(&marker).unwrap().modified().unwrap();
        fs::write(directory.join("existing-data"), b"preserve me").unwrap();
        initialize(&directory, Some(&expected)).unwrap();
        assert_eq!(fs::read(&marker).unwrap(), expected.as_bytes());
        assert_eq!(fs::metadata(marker).unwrap().modified().unwrap(), modified);
        assert_eq!(fs::read(directory.join("existing-data")).unwrap(), b"preserve me");
    }

    #[test]
    fn mismatched_chain_genesis_contract_and_malformed_marker_preserve_files() {
        let params = pq_devnet_params();
        let expected = identity(&params).unwrap();
        let mut other_chain = params.clone();
        other_chain.pq_chain_id = Some([7; 32]);
        let mut other_genesis = params;
        other_genesis.genesis.hash = Hash::from_bytes([8; 32]);
        for invalid in [
            identity(&other_chain).unwrap(),
            identity(&other_genesis).unwrap(),
            expected.replace(&format!("payment-version={PQ_PAYMENT_CONTRACT_VERSION}"), "payment-version=0"),
            String::new(),
            "malformed".into(),
        ] {
            let temp = tempfile::tempdir().unwrap();
            fs::write(temp.path().join(MARKER), &invalid).unwrap();
            fs::write(temp.path().join("existing-data"), b"preserve me").unwrap();
            assert!(initialize(temp.path(), Some(&expected)).is_err());
            assert_eq!(fs::read(temp.path().join(MARKER)).unwrap(), invalid.as_bytes());
            assert_eq!(fs::read(temp.path().join("existing-data")).unwrap(), b"preserve me");
            assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2);
        }
    }

    #[test]
    fn old_and_current_admission_markers_are_incompatible_without_rewriting_data() {
        let current = identity(&pq_devnet_params()).unwrap();
        let old = current.replace(&format!("payment-version={PQ_PAYMENT_CONTRACT_VERSION}\n"), "payment-version=1\n");
        assert_ne!(current, old);
        // The unchanged exact marker check also models the old binary's
        // expected revision 1 when it is given a revision 2 directory.
        for (stored, expected) in [(&old, &current), (&current, &old)] {
            let temp = tempfile::tempdir().unwrap();
            let marker = temp.path().join(MARKER);
            fs::write(&marker, stored).unwrap();
            fs::write(temp.path().join("existing-data"), b"preserve me").unwrap();
            let modified = fs::metadata(&marker).unwrap().modified().unwrap();
            assert!(matches!(check(temp.path(), Some(expected)), Err(error) if error.kind() == ErrorKind::InvalidData));
            assert!(initialize(temp.path(), Some(expected)).is_err());
            assert_eq!(fs::read(&marker).unwrap(), stored.as_bytes());
            assert_eq!(fs::metadata(&marker).unwrap().modified().unwrap(), modified);
            assert_eq!(fs::read(temp.path().join("existing-data")).unwrap(), b"preserve me");
            assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2);
        }
    }

    #[test]
    fn populated_unmarked_directory_is_not_adopted_and_legacy_is_unchanged() {
        let temp = tempfile::tempdir().unwrap();
        let expected = identity(&pq_devnet_params()).unwrap();
        fs::write(temp.path().join("existing-data"), b"preserve me").unwrap();
        assert!(initialize(temp.path(), Some(&expected)).is_err());
        initialize(temp.path(), None).unwrap();
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
        assert_eq!(fs::read(temp.path().join("existing-data")).unwrap(), b"preserve me");
        fs::write(temp.path().join(MARKER), &expected).unwrap();
        assert!(initialize(temp.path(), None).is_err(), "legacy must refuse a PQ marker");
        assert_eq!(fs::read(temp.path().join(MARKER)).unwrap(), expected.as_bytes());
    }
}
