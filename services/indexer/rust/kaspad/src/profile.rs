use kaspa_consensus_core::config::params::PqProfile;
use kaspa_rpc_core::RpcHash;

/// The chain this writer may index, taken from the local trusted consensus parameters, never from a node's answer
/// (F07/F08, I0.4: `getBlockDagInfo.network` is only the network category, such as `devnet` or `testnet-1`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustedProfile {
    pub name: &'static str,
    pub chain: RpcHash,
    pub genesis: RpcHash,
}

/// The PQ profiles Core defines (`PqProfile`), each with its own Chain ID and Genesis. ADDRESS_PROFILE names one.
pub const PROFILES: [PqProfile; 3] = [PqProfile::Devnet1, PqProfile::T32Devnet1, PqProfile::Testnet1];

impl TrustedProfile {
    /// The ADDRESS_PROFILE values of the release bundle this writer supports: the names of `PROFILES`.
    pub fn from_name(name: &str) -> Option<TrustedProfile> {
        let profile = PROFILES.into_iter().find(|p| p.name() == name)?;
        let params = profile.params();
        Some(TrustedProfile { name: profile.name(), chain: RpcHash::from_bytes(params.pq_chain_id?), genesis: params.genesis.hash })
    }

    /// The supported names, for messages.
    pub fn names() -> String {
        PROFILES.map(|p| p.name()).join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::config::params::{pq_devnet_params, pq_testnet_params};

    #[test]
    fn every_core_pq_profile_is_trusted_by_its_own_chain_and_genesis() {
        for (name, params) in [("pq-devnet-1", pq_devnet_params()), ("pq-testnet-1", pq_testnet_params())] {
            let p = TrustedProfile::from_name(name).unwrap();
            assert_eq!((p.name, p.chain, p.genesis), (name, RpcHash::from_bytes(params.pq_chain_id.unwrap()), params.genesis.hash));
        }
        let all: Vec<_> = PROFILES.iter().map(|p| TrustedProfile::from_name(p.name()).unwrap()).collect();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!(a.chain != b.chain && a.genesis != b.genesis, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn a_name_core_does_not_define_is_refused() {
        for name in ["", "devnet", "testnet-1", "kaspa-testnet-1", "pq-testnet-2", "PQ-DEVNET-1"] {
            assert_eq!(TrustedProfile::from_name(name), None, "{name}");
        }
        assert_eq!(TrustedProfile::names(), "pq-devnet-1, pq-t32-devnet-1, pq-testnet-1");
    }
}
