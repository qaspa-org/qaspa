use kaspa_consensus_core::config::params::PqProfile;
use kaspa_rpc_core::RpcHash;

/// The chain this writer may index, taken from the local trusted consensus parameters, never from a node's answer
/// (F07/F08, I0.4: `getBlockDagInfo.network` alone cannot establish identity).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustedProfile {
    pub name: &'static str,
    pub chain: RpcHash,
    pub genesis: RpcHash,
}

impl TrustedProfile {
    /// The ADDRESS_PROFILE values of the release bundle this writer supports.
    pub fn from_name(name: &str) -> Option<TrustedProfile> {
        let profile = [PqProfile::Devnet1, PqProfile::Testnet2].into_iter().find(|p| p.name() == name)?;
        let params = profile.params();
        Some(Self { name: profile.name(), chain: RpcHash::from_bytes(params.pq_chain_id?), genesis: params.genesis.hash })
    }
}
