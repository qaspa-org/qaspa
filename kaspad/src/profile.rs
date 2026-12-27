//! Immutable binding of each explicitly selected PQ profile, with its admission contract, to its node directory.

use kaspa_consensus_core::config::params::Params;
#[cfg(test)]
use kaspa_consensus_core::constants::PQ_PAYMENT_CONTRACT_VERSION;
use kaspa_hashes::Hash;
use std::{
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Write},
    path::Path,
};

const MARKER: &str = "pq-profile";

pub(crate) fn identity(params: &Params) -> Option<String> {
    let profile = params.validate_pq_profile().expect("validated node profile")?;
    let mut marker = format!(
        "chain-id={}\ngenesis-hash={}\npayment-version={}\n",
        Hash::from_bytes(profile.chain_id()),
        params.genesis.hash,
        profile.admission_version(),
    );
    if profile.uses_quhash() {
        marker.push_str("state-commitment=quhash-v1\ndb-version=6\n");
    }
    #[cfg(feature = "quhash-test-fixture")]
    if params.is_short_quhash_fixture() {
        marker.push_str("fixture=short-depth\n");
    }
    Some(marker)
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
    use kaspa_consensus_core::config::params::{PqProfile, pq_devnet_params, pq_testnet_params};

    #[test]
    fn pq_testnet3_marker_binds_state_and_rejects_partial_or_foreign_data() {
        let candidate = identity(&PqProfile::Testnet3.params()).unwrap();
        assert!(candidate.ends_with("payment-version=3\nstate-commitment=quhash-v1\ndb-version=6\n"));
        for invalid in [
            identity(&pq_testnet_params()).unwrap(),
            candidate.replace("payment-version=3", "payment-version=2"),
            candidate.replace("quhash-v1", "quhash-v2"),
            candidate.replace("db-version=6", "db-version=8"),
            candidate.trim_end().to_string(),
        ] {
            let temp = tempfile::tempdir().unwrap();
            fs::write(temp.path().join(MARKER), &invalid).unwrap();
            assert!(initialize(temp.path(), Some(&candidate)).is_err());
            assert_eq!(fs::read(temp.path().join(MARKER)).unwrap(), invalid.as_bytes());
        }
        let temp = tempfile::tempdir().unwrap();
        initialize(temp.path(), Some(&candidate)).unwrap();
        initialize(temp.path(), Some(&candidate)).unwrap();
        assert!(check(temp.path(), None).is_err());
        assert!(check(temp.path(), identity(&pq_testnet_params()).as_deref()).is_err());
        #[cfg(unix)]
        {
            let link = temp.path().join(MARKER);
            let target = temp.path().join("other");
            fs::rename(&link, &target).unwrap();
            std::os::unix::fs::symlink(&target, &link).unwrap();
            assert!(initialize(temp.path(), Some(&candidate)).is_err());
            assert!(link.is_symlink());
        }
    }

    #[test]
    fn pq_concurrent_creators_never_adopt_different_identity() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().join("datadir");
        let barrier = std::sync::Barrier::new(2);
        let expected = [identity(&pq_testnet_params()).unwrap(), identity(&PqProfile::Testnet3.params()).unwrap()];
        let results = std::thread::scope(|scope| {
            let (dir, ready) = (&directory, &barrier);
            let handles = expected.each_ref().map(|marker| {
                scope.spawn(move || {
                    ready.wait();
                    initialize(dir, Some(marker))
                })
            });
            handles.map(|handle| handle.join().unwrap())
        });
        assert_ne!(results[0].is_ok(), results[1].is_ok());
        let winner = usize::from(results[1].is_ok());
        assert_eq!(fs::read(directory.join(MARKER)).unwrap(), expected[winner].as_bytes());
        assert!(check(&directory, Some(&expected[winner])).unwrap());
        assert!(check(&directory, Some(&expected[1 - winner])).is_err());
    }

    #[test]
    fn testnet_marker_preserves_the_existing_pilot() {
        // The deployed pilot's frozen marker (admission revision 1). This binary's devnet identity differs only in
        // the admission revision, so it refuses the pilot's directory and leaves it to the pilot's own binary.
        let old = "chain-id=3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d\ngenesis-hash=1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8\npayment-version=1\n".to_owned();
        let current = identity(&pq_devnet_params()).unwrap();
        assert_eq!(current, old.replace("payment-version=1\n", &format!("payment-version={PQ_PAYMENT_CONTRACT_VERSION}\n")));
        assert_ne!(current, old);
        let testnet = identity(&pq_testnet_params()).unwrap();
        assert!(testnet.contains("state-commitment=quhash-v1"));
        let temp = tempfile::tempdir().unwrap();
        initialize(temp.path(), Some(&old)).unwrap();
        assert!(initialize(temp.path(), Some(&current)).is_err());
        assert!(initialize(temp.path(), Some(&testnet)).is_err());
        assert_eq!(fs::read(temp.path().join(MARKER)).unwrap(), old.as_bytes());
        let fresh = temp.path().join("separate-testnet");
        initialize(&fresh, Some(&testnet)).unwrap();
        assert!(check(&fresh, Some(&testnet)).unwrap());
        assert!(check(&fresh, Some(&old)).is_err());
    }

    #[test]
    fn testnet_profile_cannot_adopt_pilot_directory() {
        let public = identity(&PqProfile::Testnet2.params()).unwrap();
        assert!(public.contains("state-commitment=quhash-v1"));
        let temp = tempfile::tempdir().unwrap();
        let old = identity(&PqProfile::Devnet1.params()).unwrap();
        initialize(temp.path(), Some(&old)).unwrap();
        assert!(initialize(temp.path(), Some(&public)).is_err());
        assert_eq!(fs::read(temp.path().join(MARKER)).unwrap(), old.as_bytes());
        let fresh = temp.path().join("separate-public");
        initialize(&fresh, Some(&public)).unwrap();
        assert!(check(&fresh, Some(&public)).unwrap());
        assert!(check(&fresh, Some(&old)).is_err());
    }

    #[test]
    fn data_of_the_first_pq_testnet_2_chain_is_never_adopted() {
        // The marker written by release 0.1.0: same network name and directory, other chain, genesis and payment rules.
        let old = "chain-id=d6c302407cab7919b99e4607e5c624d80362815ae7debfadb2a5cd41126923d7\ngenesis-hash=b6ef956032fadb5190a0a02d2f22efaf5e6310f9743313656a1b940d409b4db4\npayment-version=2\n";
        let current = identity(&pq_testnet_params()).unwrap();
        for (stored, expected) in [(old, current.as_str()), (current.as_str(), old)] {
            let temp = tempfile::tempdir().unwrap();
            initialize(temp.path(), Some(stored)).unwrap();
            fs::write(temp.path().join("existing-data"), b"preserve me").unwrap();
            assert!(check(temp.path(), Some(expected)).is_err());
            assert!(initialize(temp.path(), Some(expected)).is_err());
            assert_eq!(fs::read(temp.path().join(MARKER)).unwrap(), stored.as_bytes());
            assert_eq!(fs::read(temp.path().join("existing-data")).unwrap(), b"preserve me");
        }
    }

    #[test]
    fn retired_testnet_and_devnet32_markers_are_never_adopted() {
        let public = identity(&pq_testnet_params()).unwrap();
        // Frozen identities from the retired profiles, including their old state binding.
        for (directory, chain, genesis) in [
            (
                "qaspa-pq-testnet-1",
                "22a8d0aeffa5030e8120b13e0acfd9eeed8b9496c91d6451eedf4085e66c5b21",
                "a8f7f78e8ab9724cd29624143ae29e02cf98d9046c24cd670214a9739ae7e2a8",
            ),
            (
                "qaspa-pq-t32-devnet-1",
                "72be3bf4d64e0f902b93f8d5e42dbf2583147b0e2e2a82fa0a1a02d5d2b99166",
                "38a51038d24a010826a6cf7cd714545759d08b5e3546aa4cc6e85884f3dbc9ef",
            ),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let directory = temp.path().join(directory);
            let old = format!(
                "chain-id={chain}\ngenesis-hash={genesis}\npayment-version=1\nstate-commitment=canonical-patricia-blake2b256-v1\nstate-record-codec=outpoint-daa-amount-coinbase-script-v1\n"
            );
            initialize(&directory, Some(&old)).unwrap();
            fs::write(directory.join("existing-data"), b"preserve me").unwrap();
            assert!(check(&directory, Some(&public)).is_err());
            assert!(initialize(&directory, Some(&public)).is_err());
            assert_eq!(fs::read(directory.join(MARKER)).unwrap(), old.as_bytes());
            assert_eq!(fs::read(directory.join("existing-data")).unwrap(), b"preserve me");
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
        for invalid in [
            expected.replace(&Hash::from_bytes(params.pq_chain_id.unwrap()).to_string(), &"07".repeat(32)),
            expected.replace(&params.genesis.hash.to_string(), &"08".repeat(32)),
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
