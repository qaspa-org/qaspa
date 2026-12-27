//! Payout address check shared by `--check-payout` and deployment preflight: the standard address decoder
//! (prefix, checksum, version, payload length), then a Qaspa PQ profile and the PQ reward address type. The decoder
//! already admits only the compact PQ type under a PQ prefix; the version check keeps that requirement explicit here.

use anyhow::{anyhow, ensure};
use kaspa_addresses::{Address, Version};
use kaspa_consensus_core::config::params::PqProfile;

/// Decode `text` and require a PQ profile address of the compact payment type for that profile.
pub fn check_payout(text: &str) -> anyhow::Result<(Address, PqProfile)> {
    let (address, profile) = decode_payout(text)?;
    let profile = profile.ok_or_else(|| anyhow!("payout address prefix {} is not a Qaspa PQ profile", address.prefix))?;
    Ok((address, profile))
}

/// Historical non-PQ payouts remain usable only with a non-PQ endpoint.
pub fn mining_payout(text: &str) -> anyhow::Result<Address> {
    let (address, profile) = decode_payout(text)?;
    if let Some(profile) = profile {
        ensure!(PqProfile::from_prefix(address.prefix) == Some(profile), "offline qualification payout cannot be mined");
    }
    Ok(address)
}

fn decode_payout(text: &str) -> anyhow::Result<(Address, Option<PqProfile>)> {
    let address = Address::try_from(text).map_err(|error| anyhow!("payout address does not decode: {error}"))?;
    let Some(profile) = PqProfile::ALL.into_iter().find(|p| p.prefix() == address.prefix) else {
        return Ok((address, None));
    };
    ensure!(
        address.version == Version::PubKeyMLDSAHash,
        "payout address version {} is not {} (the PQ reward address type)",
        address.version,
        Version::PubKeyMLDSAHash
    );
    ensure!(address.payload.len() == profile.payment_suite().commitment_len(), "incorrect payment commitment length");
    Ok((address, Some(profile)))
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
    fn qualification_profile_matches_independent_payout_vectors() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!("../../../testing/fixtures/pq_testnet3.json")).unwrap();
        for row in fixture["addresses"].as_array().unwrap() {
            let (address, profile) = check_payout(row["address"].as_str().unwrap()).unwrap();
            assert_eq!(profile, PqProfile::Testnet3);
            assert!(mining_payout(row["address"].as_str().unwrap()).is_err());
            assert_eq!(address.to_string(), row["address"]);
            assert_eq!(profile.payment_suite().suite_byte(), fixture["suite_byte"].as_u64().unwrap() as u8);
        }
        for invalid in fixture["reject"].as_array().unwrap() {
            assert!(check_payout(invalid.as_str().unwrap()).is_err());
        }
    }

    #[test]
    fn rejects_bad_checksum_short_prefix_only_and_other_types() {
        let mut broken = TESTNET_FIXTURE.to_owned();
        broken.replace_range(broken.len() - 1.., "4");
        assert!(check_payout(&broken).is_err());
        assert!(check_payout("qaspa-test2abc").is_err());
        assert!(check_payout("").is_err());
        for profile in PqProfile::ALL {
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
