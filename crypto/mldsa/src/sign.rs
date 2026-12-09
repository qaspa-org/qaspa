//! ML-DSA signature generation

use crate::{error::*, keypair::SecretKey, params::MlDsaLevel};
use serde::{Deserialize, Serialize};
use std::fmt;

/// ML-DSA digital signature
///
/// Size depends on security level:
/// - Level 2: 2420 bytes
/// - Level 3: 3309 bytes
/// - Level 5: 4627 bytes
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct Signature {
    pub(crate) bytes: Vec<u8>,
    pub(crate) level: MlDsaLevel,
}

impl Signature {
    /// Creates a signature from bytes
    pub fn from_bytes(bytes: &[u8], level: MlDsaLevel) -> Result<Self> {
        if bytes.len() != level.signature_len() {
            return Err(MlDsaError::InvalidSignatureLength { expected: level.signature_len(), actual: bytes.len() });
        }
        Ok(Self { bytes: bytes.to_vec(), level })
    }

    /// Returns the raw bytes of the signature
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Returns the security level
    pub fn level(&self) -> MlDsaLevel {
        self.level
    }

    /// Returns the size in bytes
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Always returns false (signatures are never empty)
    pub fn is_empty(&self) -> bool {
        false
    }

    /// Converts to hex string for display
    pub fn to_hex(&self) -> String {
        hex::encode(&self.bytes)
    }
}

impl<'de> Deserialize<'de> for Signature {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct SignatureSerde {
            bytes: Vec<u8>,
            level: MlDsaLevel,
        }

        let decoded = SignatureSerde::deserialize(deserializer)?;
        Signature::from_bytes(&decoded.bytes, decoded.level).map_err(serde::de::Error::custom)
    }
}

impl fmt::Debug for Signature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Signature({}..{} [{} bytes, {}])",
            &self.to_hex()[..8],
            &self.to_hex()[self.to_hex().len() - 8..],
            self.len(),
            self.level
        )
    }
}

impl fmt::Display for Signature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_hex())
    }
}

/// Signs a message using the ML-DSA algorithm
///
/// # Arguments
///
/// * `message` - The message to sign (arbitrary length)
/// * `secret_key` - The secret key to use for signing
///
/// # Returns
///
/// A detached ML-DSA signature
///
/// # Example
///
/// ```
/// use kaspa_mldsa::{generate_keypair, sign, verify, MlDsaLevel};
///
/// let keypair = generate_keypair(MlDsaLevel::Level2).unwrap();
/// let message = b"Hello, quantum world!";
/// let signature = sign(message, &keypair.secret_key).unwrap();
///
/// assert!(verify(message, &signature, &keypair.public_key));
/// ```
pub fn try_sign(message: &[u8], secret_key: &SecretKey) -> Result<Signature> {
    let level = secret_key.level();
    let sig_bytes = match level {
        MlDsaLevel::Level2 => sign_legacy::<ml_dsa::MlDsa44>(message, secret_key.as_bytes())?,
        MlDsaLevel::Level3 => sign_legacy::<ml_dsa::MlDsa65>(message, secret_key.as_bytes())?,
        MlDsaLevel::Level5 => sign_legacy::<ml_dsa::MlDsa87>(message, secret_key.as_bytes())?,
    };
    Ok(Signature { bytes: sig_bytes, level })
}

// The inherited API retains its expanded-material, empty-context behavior for
// legacy profiles. It is not an import or signer route for ordinary B payments.
fn sign_legacy<P: ml_dsa::MlDsaParams>(message: &[u8], secret_key: &[u8]) -> Result<Vec<u8>> {
    use ml_dsa::Signer;
    let encoded = ml_dsa::ExpandedSigningKeyBytes::<P>::try_from(secret_key)
        .map_err(|_| MlDsaError::SigningFailed("invalid legacy secret key length".into()))?;
    let encoded = zeroize::Zeroizing::new(encoded);
    #[allow(deprecated)]
    let key = ml_dsa::ExpandedSigningKey::<P>::from_expanded(&encoded);
    let signature = key.try_sign(message).map_err(|_| MlDsaError::SigningFailed("legacy ML-DSA signing failed".into()))?;
    Ok(signature.encode().as_slice().to_vec())
}

pub fn sign(message: &[u8], secret_key: &SecretKey) -> Result<Signature> {
    try_sign(message, secret_key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keypair::generate_keypair;

    #[test]
    fn test_sign_level2() {
        let kp = generate_keypair(MlDsaLevel::Level2).unwrap();
        let msg = b"test message";
        let sig = sign(msg, &kp.secret_key).unwrap();

        assert_eq!(sig.len(), 2420);
        assert_eq!(sig.level(), MlDsaLevel::Level2);
    }

    #[test]
    fn test_sign_level3() {
        let kp = generate_keypair(MlDsaLevel::Level3).unwrap();
        let msg = b"test message";
        let sig = sign(msg, &kp.secret_key).unwrap();

        assert_eq!(sig.len(), 3309);
        assert_eq!(sig.level(), MlDsaLevel::Level3);
    }

    #[test]
    fn test_sign_different_messages() {
        let kp = generate_keypair(MlDsaLevel::Level2).unwrap();
        let sig1 = sign(b"message1", &kp.secret_key).unwrap();
        let sig2 = sign(b"message2", &kp.secret_key).unwrap();

        // Different messages should produce different signatures
        assert_ne!(sig1, sig2);
    }

    #[test]
    fn test_signature_deterministic() {
        let kp = generate_keypair(MlDsaLevel::Level2).unwrap();
        let msg = b"deterministic test";

        // ML-DSA signatures are deterministic (same message + key → same signature)
        let sig1 = sign(msg, &kp.secret_key).unwrap();
        let sig2 = sign(msg, &kp.secret_key).unwrap();

        assert_eq!(sig1, sig2);
    }

    #[test]
    fn test_signature_from_bytes_invalid_length() {
        let bytes = vec![0u8; 100]; // Wrong length
        let result = Signature::from_bytes(&bytes, MlDsaLevel::Level2);
        assert!(result.is_err());
    }

    #[test]
    fn test_signature_display_debug() {
        let kp = generate_keypair(MlDsaLevel::Level2).unwrap();
        let msg = b"test";
        let sig = sign(msg, &kp.secret_key).unwrap();

        // Test hex encoding
        let hex = sig.to_hex();
        assert_eq!(hex.len(), 2420 * 2); // 2 chars per byte

        // Test Display trait
        let display_str = format!("{sig}");
        assert_eq!(display_str, hex);

        // Test Debug trait
        let debug_str = format!("{sig:?}");
        assert!(debug_str.contains("Signature"));
        assert!(debug_str.contains("2420 bytes"));
        assert!(debug_str.contains("Level2"));
    }

    #[test]
    fn test_signature_is_empty() {
        let kp = generate_keypair(MlDsaLevel::Level2).unwrap();
        let sig = sign(b"test", &kp.secret_key).unwrap();

        assert!(!sig.is_empty());
        assert_eq!(sig.len(), 2420);
    }

    #[test]
    fn test_signature_level() {
        for level in [MlDsaLevel::Level2, MlDsaLevel::Level3, MlDsaLevel::Level5] {
            let kp = generate_keypair(level).unwrap();
            let sig = sign(b"test", &kp.secret_key).unwrap();
            assert_eq!(sig.level(), level);
        }
    }

    #[test]
    fn test_signature_from_bytes_valid() {
        let kp = generate_keypair(MlDsaLevel::Level2).unwrap();
        let sig = sign(b"test", &kp.secret_key).unwrap();

        // Recreate from bytes
        let sig2 = Signature::from_bytes(sig.as_bytes(), MlDsaLevel::Level2).unwrap();
        assert_eq!(sig, sig2);
    }

    #[test]
    fn test_signature_serde() {
        let kp = generate_keypair(MlDsaLevel::Level2).unwrap();
        let sig = sign(b"test", &kp.secret_key).unwrap();

        // Test JSON serialization
        let json = serde_json::to_string(&sig).unwrap();
        let deserialized: Signature = serde_json::from_str(&json).unwrap();
        assert_eq!(sig, deserialized);
    }

    #[test]
    fn test_signature_serde_rejects_wrong_length() {
        let json = r#"{"bytes":[1,2,3],"level":"Level2"}"#;
        let decoded: std::result::Result<Signature, _> = serde_json::from_str(json);
        assert!(decoded.is_err());
    }

    #[test]
    fn test_try_sign_rejects_invalid_secret_key_length() {
        let sk = SecretKey { bytes: vec![0u8; 1], level: MlDsaLevel::Level2 };
        let result = try_sign(b"msg", &sk);
        assert!(result.is_err());
    }
}
