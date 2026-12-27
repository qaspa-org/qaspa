//! # kaspa-mldsa
//!
//! ML-DSA (CRYSTALS-Dilithium) post-quantum digital signatures for Qaspa.
//!
//! This crate provides a clean, type-safe API for ML-DSA signatures based on the
//! NIST FIPS 204 final standard. It wraps the `ml-dsa` RustCrypto implementation
//! with additional safety and usability features.
//!
//! ## Parameter sets and assurance
//!
//! ML-DSA-44, ML-DSA-65, and ML-DSA-87 target NIST security categories 2, 3,
//! and 5, respectively. Parameter categories do not by themselves establish
//! entropy-source, implementation, or deployment assurance.
//!
//! [`PaymentKey`] implements the ordinary-payment contract with ML-DSA-44 or ML-DSA-87,
//! a fixed nonempty context, seed-backed keys, and fallible hedged signing.
//! Payment key generation and signing currently support Linux x86_64 and use
//! the operating system's randomness source; entropy qualification remains a
//! separate release requirement.
//!
//! The multi-parameter APIs below remain available for inherited signing
//! profiles, which use their own key formats and message contracts.
//!
//! ## Legacy API example
//!
//! ```rust
//! use kaspa_mldsa::{MlDsaLevel, generate_keypair, sign, verify};
//!
//! // Generate a keypair
//! let keypair = generate_keypair(MlDsaLevel::Level2).unwrap();
//!
//! // Sign a message
//! let message = b"Hello, quantum-resistant world!";
//! let signature = sign(message, &keypair.secret_key).unwrap();
//!
//! // Verify the signature
//! assert!(verify(message, &signature, &keypair.public_key));
//! ```

mod error;
mod keypair;
mod master;
mod params;
mod payment;
mod sign;
mod verify;

pub use error::{MlDsaError, Result};
pub use keypair::{MlDsaKeypair, PrivateKey, PublicKey, SecretKey, generate_keypair, try_generate_keypair};
pub use master::{MASTER_SEED_LEN, MasterSeed, derive_keypair_from_master_seed, derive_keypair_from_seed};
pub use params::{MASTER_SIGN_DOMAIN_DELEGATION, MlDsaLevel};
pub use payment::{
    PAYMENT_CONTEXT, PAYMENT_SEED_LEN, PAYMENT_SEED_VERSION, PAYMENT_SUITE, PaymentKey, payment_commitment,
    payment_commitment_for_suite, verify_payment, verify_payment_for_suite,
};
pub use sign::{Signature, sign, try_sign};
pub use verify::verify;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_sign_verify() {
        let keypair = generate_keypair(MlDsaLevel::Level2).unwrap();
        let message = b"test message";
        let sig = sign(message, &keypair.secret_key).unwrap();
        assert!(verify(message, &sig, &keypair.public_key));
    }

    #[test]
    fn test_invalid_signature() {
        let keypair = generate_keypair(MlDsaLevel::Level2).unwrap();
        let message = b"test message";
        let mut sig = sign(message, &keypair.secret_key).unwrap();

        // Corrupt signature
        sig.bytes[0] ^= 0xFF;

        assert!(!verify(message, &sig, &keypair.public_key));
    }

    #[test]
    fn test_wrong_message() {
        let keypair = generate_keypair(MlDsaLevel::Level2).unwrap();
        let message = b"original message";
        let sig = sign(message, &keypair.secret_key).unwrap();

        let wrong_message = b"tampered message";
        assert!(!verify(wrong_message, &sig, &keypair.public_key));
    }

    #[test]
    fn test_all_security_levels() {
        for level in [MlDsaLevel::Level2, MlDsaLevel::Level3, MlDsaLevel::Level5] {
            let keypair = generate_keypair(level).unwrap();
            let message = b"test";
            let sig = sign(message, &keypair.secret_key).unwrap();
            assert!(verify(message, &sig, &keypair.public_key));
        }
    }
}
