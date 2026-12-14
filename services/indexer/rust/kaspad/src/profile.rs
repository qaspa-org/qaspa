use kaspa_consensus_core::config::params::pq_devnet_params;
use kaspa_rpc_core::RpcHash;

/// The chain this writer may index, taken from the local trusted consensus parameters, never from a node's answer
/// (F07/F08, I0.4: `getBlockDagInfo.network` is only `devnet`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustedProfile {
    pub name: &'static str,
    pub chain: RpcHash,
    pub genesis: RpcHash,
}

impl TrustedProfile {
    /// The ADDRESS_PROFILE values of the release bundle this writer supports.
    pub fn from_name(name: &str) -> Option<TrustedProfile> {
        match name {
            "pq-devnet-1" => {
                let params = pq_devnet_params();
                Some(TrustedProfile {
                    name: "pq-devnet-1",
                    chain: RpcHash::from_bytes(params.pq_chain_id?),
                    genesis: params.genesis.hash,
                })
            }
            _ => None,
        }
    }
}
