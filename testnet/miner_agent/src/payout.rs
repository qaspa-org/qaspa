//! Payout address check shared by `--check-payout` and deployment preflight: the standard address decoder
//! (prefix, checksum, version, payload length), then a Qaspa PQ profile and the PQ reward address type. The decoder
//! already admits only the compact PQ type under a PQ prefix; the version check keeps that requirement explicit here.

use anyhow::{anyhow, ensure};
use kaspa_addresses::{Address, Version};
use kaspa_consensus_core::config::params::PqProfile;

/// Decode `text` and require a PQ profile address of the compact ML-DSA-44 payment type.
pub fn check_payout(text: &str) -> anyhow::Result<(Address, PqProfile)> {
    let address = Address::try_from(text).map_err(|error| anyhow!("payout address does not decode: {error}"))?;
    let profile = PqProfile::from_prefix(address.prefix)
        .ok_or_else(|| anyhow!("payout address prefix {} is not a Qaspa PQ profile", address.prefix))?;
    ensure!(
        address.version == Version::PubKeyMLDSAHash,
        "payout address version {} is not {} (the PQ reward address type)",
        address.version,
        Version::PubKeyMLDSAHash
    );
    Ok((address, profile))
}

/// One line of JSON for `--check-payout`.
pub fn report(address: &Address, profile: PqProfile) -> String {
    serde_json::json!({
        "address": address.to_string(),
        "profile": profile.name(),
        "prefix": address.prefix.to_string(),
        "version": address.version.to_string(),
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_addresses::Prefix;

    const TESTNET_FIXTURE: &str = "qaspa-test21qvqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqh7dmz3";

    #[test]
    fn accepts_a_pq_testnet_reward_address() {
        let (address, profile) = check_payout(TESTNET_FIXTURE).unwrap();
        assert_eq!(profile, PqProfile::Testnet2);
        assert_eq!(address.to_string(), TESTNET_FIXTURE);
        let report: serde_json::Value = serde_json::from_str(&report(&address, profile)).unwrap();
        assert_eq!(report["profile"], "pq-testnet-2");
        assert_eq!(report["version"], "PubKeyMLDSAHash");
    }

    #[test]
    fn rejects_bad_checksum_short_prefix_only_and_other_types() {
        let mut broken = TESTNET_FIXTURE.to_owned();
        broken.replace_range(broken.len() - 1.., "4");
        assert!(check_payout(&broken).is_err());
        assert!(check_payout("qaspa-test2abc").is_err());
        assert!(check_payout("").is_err());
        for profile in [PqProfile::Devnet1, PqProfile::Testnet2] {
            let ok = Address::try_new(profile.prefix(), Version::PubKeyMLDSAHash, &[7; 32]).unwrap();
            assert_eq!(check_payout(&ok.to_string()).unwrap().1, profile);
        }
        // The decoder admits only the compact PQ type under a PQ prefix, so a classical key can only arrive under an
        // inherited prefix, which is not a Qaspa profile.
        assert!(Address::try_new(PqProfile::Testnet2.prefix(), Version::PubKey, &[7; 32]).is_err());
        for prefix in [Prefix::Mainnet, Prefix::Testnet] {
            let classical = Address::new(prefix, Version::PubKey, &[7; 32]);
            assert!(check_payout(&classical.to_string()).is_err(), "accepted {classical}");
        }
    }
}
