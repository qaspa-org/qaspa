//! Ordinary PQ payment keys and the fixed-context ML-DSA-44 external interface.
//!
//! A seed belongs to one independently generated payment key. It is not a master
//! seed for later inventory. Storage/backup encryption and coverage belong to the
//! wallet. This module never submits a transaction or chooses its signing bytes.

use crate::{MlDsaError, MlDsaLevel, PublicKey, Result, Signature};
use kaspa_hashes::QaspaPaymentKeyHash;
use ml_dsa::signature::rand_core::{TryCryptoRng, TryRng};
use ml_dsa::{EncodedVerifyingKey, Keypair, MlDsa44, Seed, SigningKey, VerifyingKey};
use zeroize::Zeroizing;

pub const PAYMENT_SUITE: u8 = 1;
pub const PAYMENT_SEED_VERSION: u8 = 1;
pub const PAYMENT_SEED_LEN: usize = 32;
pub const PAYMENT_CONTEXT: &[u8] = b"Qaspa/PQPayment/v1";

/// An owned, validated payment key. No implicit clone or plaintext Serde codec.
///
/// The dependency's `zeroize` feature wipes its seed and expanded key on drop.
/// Export is an explicit borrow for the wallet's authenticated encryption step.
pub struct PaymentKey {
    signing_key: SigningKey<MlDsa44>,
    public_key: PublicKey,
}

impl PaymentKey {
    /// Generate one independent key using the supported host's OS random source.
    ///
    /// Functional OS randomness is not a claim of approved-RBG certification or
    /// independent cryptographic review. Those remain release qualifications.
    pub fn generate() -> Result<Self> {
        require_signing_platform()?;
        Self::generate_with_rng(&mut OsRandom)
    }

    /// Reconstruct a payment key from version 1 seed material.
    ///
    /// Expanded legacy keys and other lengths are rejected. Callers validate the
    /// record's material kind/version/suite and compare reconstructed public
    /// authorization with the stored destination before exposing the key.
    pub fn from_seed(seed: &[u8]) -> Result<Self> {
        if seed.len() != PAYMENT_SEED_LEN {
            return Err(MlDsaError::InvalidPaymentSeedLength(seed.len()));
        }
        let mut owned_seed = Zeroizing::new(Seed::default());
        owned_seed.copy_from_slice(seed);
        let signing_key = SigningKey::<MlDsa44>::from_seed(&owned_seed);
        let public_key = PublicKey::from_bytes(&signing_key.verifying_key().encode(), MlDsaLevel::Level2)?;
        Ok(Self { signing_key, public_key })
    }

    pub fn public_key(&self) -> &PublicKey {
        &self.public_key
    }

    /// Borrow secret material only for an explicitly encrypted export.
    pub fn seed(&self) -> &[u8] {
        self.signing_key.as_seed().as_slice()
    }

    /// Sign the canonical full payment message using fresh hedging randomness.
    ///
    /// The transaction layer supplies and validates chain/profile, immutable
    /// transaction fields and populated prevouts. No empty-context, deterministic
    /// or classical fallback occurs on failure.
    pub fn sign(&self, message: &[u8]) -> Result<Signature> {
        require_signing_platform()?;
        self.sign_with_rng(message, &mut OsRandom)
    }

    fn generate_with_rng(rng: &mut impl TryCryptoRng) -> Result<Self> {
        let mut seed = Zeroizing::new([0u8; PAYMENT_SEED_LEN]);
        rng.try_fill_bytes(&mut *seed).map_err(|_| MlDsaError::KeyGenerationFailed("OS randomness unavailable".into()))?;
        Self::from_seed(seed.as_slice())
    }

    fn sign_with_rng(&self, message: &[u8], rng: &mut impl TryCryptoRng) -> Result<Signature> {
        let signature = self
            .signing_key
            .expanded_key()
            .sign_randomized(message, PAYMENT_CONTEXT, rng)
            .map_err(|_| MlDsaError::SigningFailed("ML-DSA payment signing or randomness failed".into()))?;
        Signature::from_bytes(&signature.encode(), MlDsaLevel::Level2)
    }
}

fn require_signing_platform() -> Result<()> {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) { Ok(()) } else { Err(MlDsaError::UnsupportedPaymentPlatform) }
}

/// Deterministic verification through the standard pure ML-DSA external API.
/// This function uses no RNG, network, clock, wallet state or cached verdict.
pub fn verify_payment(message: &[u8], signature: &[u8], public_key: &[u8]) -> bool {
    let Ok(encoded_key) = EncodedVerifyingKey::<MlDsa44>::try_from(public_key) else {
        return false;
    };
    let Ok(signature) = ml_dsa::Signature::<MlDsa44>::try_from(signature) else {
        return false;
    };
    VerifyingKey::<MlDsa44>::decode(&encoded_key).verify_with_context(message, PAYMENT_CONTEXT, &signature)
}

/// Canonical compact authorization: keyed BLAKE2b-256 under the shared domain
/// `QaspaPaymentKeyV1`, over suite byte 1 followed by the 1,312-byte public key.
/// Network replay protection belongs to the signed message, not this digest.
pub fn payment_commitment(public_key: &[u8]) -> Result<[u8; 32]> {
    if public_key.len() != MlDsaLevel::Level2.public_key_len() {
        return Err(MlDsaError::InvalidPublicKeyLength { expected: MlDsaLevel::Level2.public_key_len(), actual: public_key.len() });
    }
    // FIPS 204 pkDecode consumes fixed-width rho/t1 fields with no padding or
    // unused encodings. Exact length is sufficient to identify canonical bytes;
    // matrix expansion belongs to the verifier, not the commitment calculation.
    let mut hash = QaspaPaymentKeyHash::new();
    hash.write([PAYMENT_SUITE]);
    hash.write(public_key);
    Ok(hash.finalize().as_bytes())
}

// Adapt the existing getrandom dependency to the stable signature crate's
// fallible RNG trait. No second RNG, buffered seed or deterministic fallback.
struct OsRandom;

impl TryRng for OsRandom {
    type Error = MlDsaError;

    fn try_next_u32(&mut self) -> Result<u32> {
        let mut bytes = Zeroizing::new([0u8; 4]);
        self.try_fill_bytes(&mut *bytes)?;
        Ok(u32::from_le_bytes(*bytes))
    }

    fn try_next_u64(&mut self) -> Result<u64> {
        let mut bytes = Zeroizing::new([0u8; 8]);
        self.try_fill_bytes(&mut *bytes)?;
        Ok(u64::from_le_bytes(*bytes))
    }

    fn try_fill_bytes(&mut self, bytes: &mut [u8]) -> Result<()> {
        getrandom::getrandom(bytes).map_err(|_| MlDsaError::KeyGenerationFailed("OS randomness unavailable".into()))
    }
}

impl TryCryptoRng for OsRandom {}

#[cfg(test)]
mod tests {
    use super::*;

    // Public disposable material. Never use these keys for real funds.
    const TEST_SEED: [u8; PAYMENT_SEED_LEN] = [0x42; PAYMENT_SEED_LEN];

    struct FailingRandom;

    impl TryRng for FailingRandom {
        type Error = MlDsaError;

        fn try_next_u32(&mut self) -> Result<u32> {
            Err(MlDsaError::KeyGenerationFailed("test RNG failure".into()))
        }

        fn try_next_u64(&mut self) -> Result<u64> {
            Err(MlDsaError::KeyGenerationFailed("test RNG failure".into()))
        }

        fn try_fill_bytes(&mut self, bytes: &mut [u8]) -> Result<()> {
            // Model an entropy source that partially writes before failing.
            bytes.fill(0x19);
            Err(MlDsaError::KeyGenerationFailed("test RNG failure".into()))
        }
    }

    impl TryCryptoRng for FailingRandom {}

    #[test]
    fn seed_reconstruction_preserves_public_authorization() {
        let key = PaymentKey::from_seed(&TEST_SEED).unwrap();
        let restored = PaymentKey::from_seed(key.seed()).unwrap();
        assert_eq!(key.seed(), restored.seed());
        assert_eq!(key.public_key(), restored.public_key());
        assert_eq!(
            payment_commitment(key.public_key().as_bytes()).unwrap(),
            payment_commitment(restored.public_key().as_bytes()).unwrap()
        );
    }

    #[test]
    fn rejects_unsupported_material_and_public_key_sizes() {
        for length in [0, 31, 33, 2560, 4032, 4896] {
            assert!(matches!(PaymentKey::from_seed(&vec![0; length]), Err(MlDsaError::InvalidPaymentSeedLength(n)) if n == length));
        }
        for length in [0, 32, 1311, 1313, 1952] {
            assert!(
                matches!(payment_commitment(&vec![0; length]), Err(MlDsaError::InvalidPublicKeyLength { actual, .. }) if actual == length)
            );
        }
    }

    #[test]
    fn key_generation_and_signing_fail_closed_on_rng_error() {
        assert!(matches!(PaymentKey::generate_with_rng(&mut FailingRandom), Err(MlDsaError::KeyGenerationFailed(_))));
        let key = PaymentKey::from_seed(&TEST_SEED).unwrap();
        assert!(matches!(key.sign_with_rng(b"test", &mut FailingRandom), Err(MlDsaError::SigningFailed(_))));
        assert_eq!(key.seed(), TEST_SEED);
    }

    #[test]
    fn dependency_secret_owners_zeroize_on_drop() {
        fn assert_wipe<T: zeroize::ZeroizeOnDrop>() {}
        assert_wipe::<SigningKey<MlDsa44>>();
        assert_wipe::<ml_dsa::ExpandedSigningKey<MlDsa44>>();
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn actual_os_generated_key_round_trip_and_hedged_signatures() {
        let generated = PaymentKey::generate().unwrap();
        let restored = PaymentKey::from_seed(generated.seed()).unwrap();
        let message = b"public disposable Qaspa payment API qualification";
        let first = generated.sign(message).unwrap();
        let second = restored.sign(message).unwrap();
        assert_ne!(first.as_bytes(), second.as_bytes());
        assert!(verify_payment(message, first.as_bytes(), restored.public_key().as_bytes()));
        assert!(verify_payment(message, second.as_bytes(), generated.public_key().as_bytes()));
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn actual_verifier_rejects_wrong_context_key_message_and_shape() {
        let key = PaymentKey::from_seed(&TEST_SEED).unwrap();
        let other = PaymentKey::from_seed(&[0x43; PAYMENT_SEED_LEN]).unwrap();
        let message = b"disposable test transaction";
        let signature = key.sign(message).unwrap();
        assert!(verify_payment(message, signature.as_bytes(), key.public_key().as_bytes()));
        assert!(!verify_payment(b"changed", signature.as_bytes(), key.public_key().as_bytes()));
        assert!(!verify_payment(message, signature.as_bytes(), other.public_key().as_bytes()));
        assert!(!verify_payment(message, &signature.as_bytes()[1..], key.public_key().as_bytes()));
        assert!(!verify_payment(message, signature.as_bytes(), &key.public_key().as_bytes()[1..]));
        let mut corrupt = signature.as_bytes().to_vec();
        corrupt[0] ^= 1;
        assert!(!verify_payment(message, &corrupt, key.public_key().as_bytes()));
        let wrong_context = key.signing_key.expanded_key().sign_randomized(message, b"wrong-context", &mut OsRandom).unwrap();
        assert!(!verify_payment(message, &wrong_context.encode(), key.public_key().as_bytes()));
        let empty_context = key.signing_key.expanded_key().sign_randomized(message, b"", &mut OsRandom).unwrap();
        assert!(!verify_payment(message, &empty_context.encode(), key.public_key().as_bytes()));
    }

    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    #[test]
    fn unsupported_platform_cannot_generate_or_sign_payment_keys() {
        assert!(matches!(PaymentKey::generate(), Err(MlDsaError::UnsupportedPaymentPlatform)));
        let key = PaymentKey::from_seed(&TEST_SEED).unwrap();
        assert!(matches!(key.sign(b"test"), Err(MlDsaError::UnsupportedPaymentPlatform)));
    }
}
