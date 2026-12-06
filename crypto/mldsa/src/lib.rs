//! # kaspa-mldsa
//!
//! ML-DSA (CRYSTALS-Dilithium) post-quantum digital signatures for QUBIC blockchain.
//!
//! This crate provides a clean, type-safe API for ML-DSA signatures based on the
//! NIST FIPS 204 final standard. It wraps the `ml-dsa` RustCrypto implementation
//! with additional safety and usability features.
//!
//! ## Security Levels
//!
//! ML-DSA supports three security levels:
//! - **Level 2** (dilithium2): 128-bit security, smallest signatures (~2.4 KB)
//! - **Level 3** (dilithium3): 192-bit security, medium signatures (~3.3 KB)
//! - **Level 5** (dilithium5): 256-bit security, largest signatures (~4.6 KB)
//!
//! For blockchain use, **Level 2** provides sufficient post-quantum security
//! while minimizing transaction size.
//!
//! ## Example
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
    PAYMENT_CONTEXT, PAYMENT_SEED_LEN, PAYMENT_SEED_VERSION, PAYMENT_SUITE, PaymentKey, payment_commitment, verify_payment,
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
