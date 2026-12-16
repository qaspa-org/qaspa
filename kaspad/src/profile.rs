//! Immutable binding of each explicitly selected PQ profile to its node directory.

use kaspa_consensus_core::{config::params::Params, utxo::state_commitment::StateCommitmentScheme};
use kaspa_hashes::Hash;
use std::{
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Write},
    path::Path,
};

const MARKER: &str = "pq-profile";

pub(crate) fn identity(params: &Params) -> Option<String> {
    params.pq_chain_id.map(|chain| {
        let mut identity = format!("chain-id={}\ngenesis-hash={}\npayment-version=1\n", Hash::from_bytes(chain), params.genesis.hash);
        // Preserve the existing pilot's marker byte for byte. The new profile also
        // binds its explicitly selected state interpretation before opening its DB.
        if params.utxo_commitment_scheme != StateCommitmentScheme::MuHash {
            let descriptor = params.utxo_commitment_scheme.descriptor();
            identity.push_str(&format!("state-commitment={}\nstate-record-codec={}\n", descriptor.scheme, descriptor.record_codec));
        }
        identity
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
    use kaspa_consensus_core::config::params::{PqProfile, pq_devnet_params, pq_t32_devnet_params};

    #[test]
    fn t32_marker_binds_state_without_reinterpreting_the_existing_pilot() {
        let old = identity(&pq_devnet_params()).unwrap();
        assert_eq!(
            old,
            "chain-id=3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d\ngenesis-hash=1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8\npayment-version=1\n"
        );
        let t32 = identity(&pq_t32_devnet_params()).unwrap();
        assert!(t32.contains("state-commitment=canonical-patricia-blake2b256-v1\n"));
        let temp = tempfile::tempdir().unwrap();
        initialize(temp.path(), Some(&old)).unwrap();
        assert!(initialize(temp.path(), Some(&t32)).is_err());
        assert_eq!(fs::read(temp.path().join(MARKER)).unwrap(), old.as_bytes());
        let fresh = temp.path().join("separate-t32");
        initialize(&fresh, Some(&t32)).unwrap();
        assert!(check(&fresh, Some(&t32)).unwrap());
        assert!(check(&fresh, Some(&old)).is_err());
    }

    #[test]
    fn public_profile_cannot_adopt_either_pilot_directory() {
        let public = identity(&PqProfile::Testnet1.params()).unwrap();
        assert!(public.contains("state-commitment=canonical-patricia-blake2b256-v1\n"));
        for old_profile in [PqProfile::Devnet1, PqProfile::T32Devnet1] {
            let temp = tempfile::tempdir().unwrap();
            let old = identity(&old_profile.params()).unwrap();
            initialize(temp.path(), Some(&old)).unwrap();
            assert!(initialize(temp.path(), Some(&public)).is_err());
            assert_eq!(fs::read(temp.path().join(MARKER)).unwrap(), old.as_bytes());
            let fresh = temp.path().join("separate-public");
            initialize(&fresh, Some(&public)).unwrap();
            assert!(check(&fresh, Some(&public)).unwrap());
            assert!(check(&fresh, Some(&old)).is_err());
        }
    }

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
            expected.replace("payment-version=1", "payment-version=2"),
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
