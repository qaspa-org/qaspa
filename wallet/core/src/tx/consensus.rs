//!
//! Helpers for obtaining consensus parameters based
//! on the network type or address prefix.
//!

use kaspa_addresses::{Address, Prefix};
use kaspa_consensus_core::{
    config::params::{DEVNET_PARAMS, MAINNET_PARAMS, Params, SIMNET_PARAMS, TESTNET_PARAMS},
    network::NetworkType,
};

/// find Consensus parameters for given Address
pub fn get_consensus_params_by_address(address: &Address) -> Params {
    if let Some(profile) = kaspa_consensus_core::config::params::PqProfile::from_prefix(address.prefix) {
        return profile.params();
    }
    match address.prefix {
        Prefix::Mainnet => MAINNET_PARAMS,
        Prefix::Testnet => TESTNET_PARAMS,
        // Offline estimates must not substitute Devnet parameters for the reserved prefix.
        Prefix::PqTestnet3 => kaspa_consensus_core::config::params::PqProfile::Testnet3.params(),
        Prefix::Simnet => SIMNET_PARAMS,
        _ => DEVNET_PARAMS,
    }
}

/// find Consensus parameters for given NetworkType
pub fn get_consensus_params_by_network(network: &NetworkType) -> Params {
    match network {
        NetworkType::Mainnet => MAINNET_PARAMS,
        NetworkType::Testnet => TESTNET_PARAMS,
        NetworkType::Simnet => SIMNET_PARAMS,
        _ => DEVNET_PARAMS,
    }
}
