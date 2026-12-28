//! Disposable test keys. The seed is stored unencrypted, so a key made here must only ever hold test coins.

use anyhow::{Context, anyhow, ensure};
use kaspa_addresses::{Address, Version};
use kaspa_consensus_core::config::params::PqProfile;
use kaspa_mldsa::{PaymentKey, payment_commitment_for_suite};
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt, path::Path};
use zeroize::Zeroizing;

/// Create a new key file readable only by its owner. An existing file is never replaced.
pub fn create(profile: PqProfile, path: &Path) -> anyhow::Result<PaymentKey> {
    let key = PaymentKey::generate_for_suite(profile.payment_suite())?;
    let text = Zeroizing::new(hex::encode(key.seed()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .with_context(|| format!("cannot create {}", path.display()))?;
    writeln!(file, "{}", text.as_str())?;
    file.sync_all()?;
    Ok(key)
}

pub fn load(profile: PqProfile, path: &Path) -> anyhow::Result<PaymentKey> {
    let text = Zeroizing::new(fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?);
    let seed = Zeroizing::new(hex::decode(text.trim()).map_err(|_| anyhow!("{} is not a key file", path.display()))?);
    Ok(PaymentKey::from_seed_for_suite(profile.payment_suite(), &seed)?)
}

pub fn address(profile: PqProfile, key: &PaymentKey) -> anyhow::Result<Address> {
    ensure!(key.suite() == profile.payment_suite(), "the key does not match the payment suite of {}", profile.name());
    let commitment = payment_commitment_for_suite(key.suite(), key.public_key().as_bytes())?;
    Ok(Address::try_new(profile.prefix(), Version::PubKeyMLDSAHash, &commitment)?)
}

/// Decode a payment address and require the profile the load runs on.
pub fn parse_address(profile: PqProfile, text: &str) -> anyhow::Result<Address> {
    let address = Address::try_from(text).map_err(|error| anyhow!("address does not decode: {error}"))?;
    ensure!(
        address.prefix == profile.prefix() && address.version == Version::PubKeyMLDSAHash,
        "{address} is not a {} payment address",
        profile.name()
    );
    Ok(address)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_file_gives_the_same_address_and_other_networks_are_refused() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("payer.key");
        fs::write(&path, format!("{}\n", "07".repeat(32))).unwrap();
        let [first, second] = [0, 1].map(|_| address(PqProfile::Testnet2, &load(PqProfile::Testnet2, &path).unwrap()).unwrap());
        assert_eq!(first, second);
        assert_eq!(parse_address(PqProfile::Testnet2, &first.to_string()).unwrap(), first);
        assert!(parse_address(PqProfile::Devnet1, &first.to_string()).is_err());
        for broken in ["", "07", "zz"] {
            fs::write(&path, broken).unwrap();
            assert!(load(PqProfile::Testnet2, &path).is_err());
        }
    }
}
