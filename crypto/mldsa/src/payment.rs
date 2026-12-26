//! Ordinary PQ payment keys and the fixed-context ML-DSA external interface.
//!
//! A seed belongs to one independently generated payment key. It is not a master
//! seed for later inventory. Storage/backup encryption and coverage belong to the
//! wallet. This module never submits a transaction or chooses its signing bytes.

use crate::{MlDsaError, MlDsaLevel, PublicKey, Result, Signature};
use kaspa_addresses::PaymentSuite;
use kaspa_hashes::QaspaPaymentKeyHash;
use ml_dsa::signature::rand_core::{TryCryptoRng, TryRng};
use ml_dsa::{EncodedVerifyingKey, Keypair, MlDsa44, MlDsa87, MlDsaParams, Seed, SigningKey, VerifyingKey};
use zeroize::Zeroizing;

/// Legacy ML-DSA-44 compatibility constants. Profile-aware code uses PaymentSuite.
// The historical bundle verifier reads these two numeric literals without
// running the candidate. Keep them tied to the typed contract at compile time.
pub const PAYMENT_SUITE: u8 = 1;
pub const PAYMENT_SEED_VERSION: u8 = 1;
const _: () = {
    assert!(PAYMENT_SUITE == PaymentSuite::Mldsa44.suite_byte());
    assert!(PAYMENT_SEED_VERSION == PaymentSuite::Mldsa44.material_version());
};
pub const PAYMENT_SEED_LEN: usize = 32;
pub const PAYMENT_CONTEXT: &[u8] = PaymentSuite::Mldsa44.signing_context();

enum PaymentSigningKey {
    Mldsa44(SigningKey<MlDsa44>),
    Mldsa87(SigningKey<MlDsa87>),
}

/// An owned, validated payment key. No implicit clone or plaintext Serde codec.
///
/// The dependency's `zeroize` feature wipes its seed and expanded key on drop.
/// Export is an explicit borrow for the wallet's authenticated encryption step.
pub struct PaymentKey {
    signing_key: PaymentSigningKey,
    public_key: PublicKey,
}

impl PaymentKey {
    /// Generate a legacy ML-DSA-44 payment key.
    pub fn generate() -> Result<Self> {
        Self::generate_for_suite(PaymentSuite::Mldsa44)
    }

    /// Reconstruct a legacy ML-DSA-44 payment key.
    pub fn from_seed(seed: &[u8]) -> Result<Self> {
        Self::from_seed_for_suite(PaymentSuite::Mldsa44, seed)
    }

    /// Generate one independent key using the supported host's OS random source.
    ///
    /// Functional OS randomness is not a claim of approved-RBG certification or
    /// independent cryptographic review. Those remain release qualifications.
    pub fn generate_for_suite(suite: PaymentSuite) -> Result<Self> {
        require_signing_platform()?;
        Self::generate_with_rng(suite, &mut OsRandom)
    }

    /// Reconstruct a payment key from version 1 seed material.
    ///
    /// Expanded legacy keys and other lengths are rejected. Callers validate the
    /// record's material kind/version/suite and compare reconstructed public
    /// authorization with the stored destination before exposing the key.
    pub fn from_seed_for_suite(suite: PaymentSuite, seed: &[u8]) -> Result<Self> {
        if seed.len() != PAYMENT_SEED_LEN {
            return Err(MlDsaError::InvalidPaymentSeedLength(seed.len()));
        }
        let mut owned_seed = Zeroizing::new(Seed::default());
        owned_seed.copy_from_slice(seed);
        Self::from_validated_seed(suite, &owned_seed)
    }

    fn from_validated_seed(suite: PaymentSuite, seed: &Seed) -> Result<Self> {
        let (signing_key, public_key) = match suite {
            PaymentSuite::Mldsa44 => {
                let key = SigningKey::<MlDsa44>::from_seed(seed);
                let public = PublicKey::from_bytes(&key.verifying_key().encode(), MlDsaLevel::Level2)?;
                (PaymentSigningKey::Mldsa44(key), public)
            }
            PaymentSuite::Mldsa87 => {
                let key = SigningKey::<MlDsa87>::from_seed(seed);
                let public = PublicKey::from_bytes(&key.verifying_key().encode(), MlDsaLevel::Level5)?;
                (PaymentSigningKey::Mldsa87(key), public)
            }
        };
        Ok(Self { signing_key, public_key })
    }

    pub fn suite(&self) -> PaymentSuite {
        match &self.signing_key {
            PaymentSigningKey::Mldsa44(_) => PaymentSuite::Mldsa44,
            PaymentSigningKey::Mldsa87(_) => PaymentSuite::Mldsa87,
        }
    }

    pub fn public_key(&self) -> &PublicKey {
        &self.public_key
    }

    /// Borrow secret material only for an explicitly encrypted export.
    pub fn seed(&self) -> &[u8] {
        match &self.signing_key {
            PaymentSigningKey::Mldsa44(key) => key.as_seed().as_slice(),
            PaymentSigningKey::Mldsa87(key) => key.as_seed().as_slice(),
        }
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

    fn generate_with_rng(suite: PaymentSuite, rng: &mut impl TryCryptoRng) -> Result<Self> {
        let mut seed = Zeroizing::new(Seed::default());
        rng.try_fill_bytes(seed.as_mut_slice()).map_err(|_| MlDsaError::KeyGenerationFailed("OS randomness unavailable".into()))?;
        Self::from_validated_seed(suite, &seed)
    }

    fn sign_with_rng(&self, message: &[u8], rng: &mut impl TryCryptoRng) -> Result<Signature> {
        match &self.signing_key {
            PaymentSigningKey::Mldsa44(key) => self.sign_typed(key, message, rng),
            PaymentSigningKey::Mldsa87(key) => self.sign_typed(key, message, rng),
        }
    }

    fn sign_typed<P: MlDsaParams>(&self, key: &SigningKey<P>, message: &[u8], rng: &mut impl TryCryptoRng) -> Result<Signature> {
        let signature = key
            .expanded_key()
            .sign_randomized(message, self.suite().signing_context(), rng)
            .map_err(|_| MlDsaError::SigningFailed("ML-DSA payment signing or randomness failed".into()))?;
        Signature::from_bytes(&signature.encode(), self.public_key.level())
    }
}

fn require_signing_platform() -> Result<()> {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) { Ok(()) } else { Err(MlDsaError::UnsupportedPaymentPlatform) }
}

/// Verify a legacy ML-DSA-44 payment.
pub fn verify_payment(message: &[u8], signature: &[u8], public_key: &[u8]) -> bool {
    verify_payment_for_suite(PaymentSuite::Mldsa44, message, signature, public_key)
}

/// Deterministic verification through the standard pure ML-DSA external API.
/// This function uses no RNG, network, clock, wallet state or cached verdict.
pub fn verify_payment_for_suite(suite: PaymentSuite, message: &[u8], signature: &[u8], public_key: &[u8]) -> bool {
    if signature.len() != suite.signature_len() || public_key.len() != suite.public_key_len() {
        return false;
    }
    let context = suite.signing_context();
    match suite {
        PaymentSuite::Mldsa44 => verify_typed::<MlDsa44>(message, context, signature, public_key),
        PaymentSuite::Mldsa87 => verify_typed::<MlDsa87>(message, context, signature, public_key),
    }
}

fn verify_typed<P: MlDsaParams>(message: &[u8], context: &[u8], signature: &[u8], public_key: &[u8]) -> bool {
    let Ok(encoded_key) = EncodedVerifyingKey::<P>::try_from(public_key) else {
        return false;
    };
    let Ok(signature) = ml_dsa::Signature::<P>::try_from(signature) else {
        return false;
    };
    VerifyingKey::<P>::decode(&encoded_key).verify_with_context(message, context, &signature)
}

/// Compute the legacy ML-DSA-44 payment commitment.
pub fn payment_commitment(public_key: &[u8]) -> Result<[u8; 32]> {
    payment_commitment_for_suite(PaymentSuite::Mldsa44, public_key)
}

/// Canonical compact authorization: keyed BLAKE2b-256 under the shared domain
/// `QaspaPaymentKeyV1`, over the suite byte followed by the encoded public key.
/// Network replay protection belongs to the signed message.
pub fn payment_commitment_for_suite(suite: PaymentSuite, public_key: &[u8]) -> Result<[u8; 32]> {
    if public_key.len() != suite.public_key_len() {
        return Err(MlDsaError::InvalidPublicKeyLength { expected: suite.public_key_len(), actual: public_key.len() });
    }
    // FIPS 204 pkDecode consumes fixed-width rho/t1 fields with no padding or
    // unused encodings. Exact length is sufficient to identify canonical bytes;
    // matrix expansion belongs to the verifier, not the commitment calculation.
    let mut hash = QaspaPaymentKeyHash::new();
    hash.write([suite.suite_byte()]);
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

    const SUITES: [PaymentSuite; 2] = [PaymentSuite::Mldsa44, PaymentSuite::Mldsa87];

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
            let partial = bytes.len() / 2;
            bytes[..partial].fill(0x19);
            Err(MlDsaError::KeyGenerationFailed("test RNG failure".into()))
        }
    }

    impl TryCryptoRng for FailingRandom {}

    #[test]
    fn seed_reconstruction_preserves_public_authorization() {
        for (suite, level) in [(PaymentSuite::Mldsa44, MlDsaLevel::Level2), (PaymentSuite::Mldsa87, MlDsaLevel::Level5)] {
            let key = PaymentKey::from_seed_for_suite(suite, &TEST_SEED).unwrap();
            let restored = PaymentKey::from_seed_for_suite(suite, key.seed()).unwrap();
            assert_eq!(key.suite(), suite);
            assert_eq!(key.seed(), TEST_SEED);
            assert_eq!(restored.seed(), TEST_SEED);
            assert_eq!(key.public_key().level(), level);
            assert_eq!(key.public_key(), restored.public_key());
            assert_eq!(
                payment_commitment_for_suite(suite, key.public_key().as_bytes()).unwrap(),
                payment_commitment_for_suite(suite, restored.public_key().as_bytes()).unwrap()
            );
        }
        assert_eq!(PaymentKey::from_seed(&TEST_SEED).unwrap().suite(), PaymentSuite::Mldsa44);
    }

    #[test]
    fn compact_commitment_binds_the_wire_suite_and_exact_public_key() {
        // Independent hashlib.blake2b(bytes([suite]) + b"\x42" * length,
        //                            key=b"QaspaPaymentKeyV1", digest_size=32)
        for (suite, length, expected) in [
            (PaymentSuite::Mldsa44, 1312, "caafaed3945910a488115b4415668ba7bb06ccb0aad85bbcada5aa5ee81967e8"),
            (PaymentSuite::Mldsa87, 2592, "f95aa68637322f61019cb31b0ed6d8c3153edbc143a7f03fab5bbdb414f82cf6"),
        ] {
            let public = vec![0x42; length];
            let actual = payment_commitment_for_suite(suite, &public).unwrap();
            assert_eq!(hex::encode(actual), expected);
            match suite {
                PaymentSuite::Mldsa44 => assert_eq!(payment_commitment(&public).unwrap(), actual),
                PaymentSuite::Mldsa87 => assert!(payment_commitment(&public).is_err()),
            }
        }
    }

    #[test]
    fn rejects_unsupported_material_and_public_key_sizes() {
        for suite in SUITES {
            for length in [0, 31, 33, 2560, 4032, 4896] {
                assert!(matches!(PaymentKey::from_seed_for_suite(suite, &vec![0; length]),
                    Err(MlDsaError::InvalidPaymentSeedLength(n)) if n == length));
            }
            let expected = suite.public_key_len();
            for actual in [0, 32, expected - 1, expected + 1, 1952] {
                assert_eq!(
                    payment_commitment_for_suite(suite, &vec![0; actual]),
                    Err(MlDsaError::InvalidPublicKeyLength { expected, actual })
                );
            }
        }
    }

    #[test]
    fn key_generation_and_signing_fail_closed_on_rng_error() {
        for suite in SUITES {
            assert!(matches!(PaymentKey::generate_with_rng(suite, &mut FailingRandom), Err(MlDsaError::KeyGenerationFailed(_))));
            let key = PaymentKey::from_seed_for_suite(suite, &TEST_SEED).unwrap();
            assert!(matches!(key.sign_with_rng(b"test", &mut FailingRandom), Err(MlDsaError::SigningFailed(_))));
            assert_eq!(key.seed(), TEST_SEED);
            assert_eq!(key.suite(), suite);
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            assert!(verify_payment_for_suite(suite, b"test", key.sign(b"test").unwrap().as_bytes(), key.public_key().as_bytes()));
        }
    }

    #[test]
    fn dependency_secret_owners_zeroize_on_drop() {
        fn assert_wipe<T: zeroize::ZeroizeOnDrop>() {}
        assert_wipe::<SigningKey<MlDsa44>>();
        assert_wipe::<ml_dsa::ExpandedSigningKey<MlDsa44>>();
        assert_wipe::<SigningKey<MlDsa87>>();
        assert_wipe::<ml_dsa::ExpandedSigningKey<MlDsa87>>();
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn actual_os_generated_key_round_trip_and_hedged_signatures() {
        for suite in SUITES {
            let generated = PaymentKey::generate_for_suite(suite).unwrap();
            let restored = PaymentKey::from_seed_for_suite(suite, generated.seed()).unwrap();
            let message = b"public disposable Qaspa payment API qualification";
            let first = generated.sign(message).unwrap();
            let second = restored.sign(message).unwrap();
            assert_eq!(generated.suite(), suite);
            assert_eq!(first.level(), generated.public_key().level());
            assert_eq!(first.len(), suite.signature_len());
            assert_ne!(first.as_bytes(), second.as_bytes());
            assert!(verify_payment_for_suite(suite, message, first.as_bytes(), restored.public_key().as_bytes()));
            assert!(verify_payment_for_suite(suite, message, second.as_bytes(), generated.public_key().as_bytes()));
        }
        assert_eq!(PaymentKey::generate().unwrap().suite(), PaymentSuite::Mldsa44);
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn actual_verifier_rejects_wrong_context_key_message_and_shape() {
        for (suite, foreign) in [(PaymentSuite::Mldsa44, PaymentSuite::Mldsa87), (PaymentSuite::Mldsa87, PaymentSuite::Mldsa44)] {
            let key = PaymentKey::from_seed_for_suite(suite, &TEST_SEED).unwrap();
            let other = PaymentKey::from_seed_for_suite(suite, &[0x43; PAYMENT_SEED_LEN]).unwrap();
            let message = b"disposable test transaction";
            let signature = key.sign(message).unwrap();
            let sig = signature.as_bytes();
            let pk = key.public_key().as_bytes();
            assert!(verify_payment_for_suite(suite, message, sig, pk));
            assert_eq!(verify_payment(message, sig, pk), suite == PaymentSuite::Mldsa44);
            assert!(!verify_payment_for_suite(foreign, message, sig, pk));
            assert!(!verify_payment_for_suite(suite, b"changed", sig, pk));
            assert!(!verify_payment_for_suite(suite, message, sig, other.public_key().as_bytes()));
            assert!(!verify_payment_for_suite(suite, message, &sig[1..], pk));
            assert!(!verify_payment_for_suite(suite, message, sig, &pk[1..]));
            assert!(!verify_payment_for_suite(suite, message, &[sig, &[0]].concat(), pk));
            assert!(!verify_payment_for_suite(suite, message, sig, &[pk, &[0]].concat()));
            let mut corrupt = sig.to_vec();
            corrupt[0] ^= 1;
            assert!(!verify_payment_for_suite(suite, message, &corrupt, pk));
            let mut malformed = sig.to_vec();
            // Last hint count exceeds either parameter set's maximum.
            *malformed.last_mut().unwrap() = 0xff;
            assert!(!verify_payment_for_suite(suite, message, &malformed, pk));
            for context in [b"wrong-context".as_slice(), b""] {
                let wrong = match &key.signing_key {
                    PaymentSigningKey::Mldsa44(k) => {
                        k.expanded_key().sign_randomized(message, context, &mut OsRandom).unwrap().encode().to_vec()
                    }
                    PaymentSigningKey::Mldsa87(k) => {
                        k.expanded_key().sign_randomized(message, context, &mut OsRandom).unwrap().encode().to_vec()
                    }
                };
                assert!(!verify_payment_for_suite(suite, message, &wrong, pk));
            }
        }
    }

    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    #[test]
    fn unsupported_platform_cannot_generate_or_sign_payment_keys() {
        assert!(matches!(PaymentKey::generate(), Err(MlDsaError::UnsupportedPaymentPlatform)));
        for suite in SUITES {
            assert!(matches!(PaymentKey::generate_for_suite(suite), Err(MlDsaError::UnsupportedPaymentPlatform)));
            let key = PaymentKey::from_seed_for_suite(suite, &TEST_SEED).unwrap();
            assert!(matches!(key.sign(b"test"), Err(MlDsaError::UnsupportedPaymentPlatform)));
        }
    }
}
