//! Consensus payment authorization is selected by the trusted profile. Neither
//! a compact output nor a witness can select a network or signature suite.

use crate::config::params::PqProfile;
use kaspa_addresses::PaymentSuite;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PqPaymentContext {
    chain_id: [u8; 32],
    suite: PaymentSuite,
}

impl PqPaymentContext {
    pub const fn from_profile(profile: PqProfile) -> Self {
        Self { chain_id: profile.chain_id(), suite: profile.payment_suite() }
    }

    /// Adapter for the original chain-only API and synthetic test domains.
    /// Always ML-DSA-44, even for bytes matching a newer chain. A zero chain
    /// still fails at message encoding. Nodes must use validated Params.
    pub const fn legacy_44(chain_id: [u8; 32]) -> Self {
        Self { chain_id, suite: PaymentSuite::Mldsa44 }
    }

    pub const fn chain_id(self) -> [u8; 32] {
        self.chain_id
    }

    pub const fn suite(self) -> PaymentSuite {
        self.suite
    }
}
