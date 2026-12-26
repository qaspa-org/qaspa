//! Derivation of PQ payment keys from a 24-word root (docs/product/execution/PQ_ROOT_WALLET_PLAN.md
//! §2.1, A1/A2). Version 1 is frozen for Testnet; Mainnet is decided separately, together with ML-DSA-87.
//!
//! Contract of derivation version 1 (descriptor: docs/product/details/WALLET_PQ_ROOT_V1.md):
//! - root: 32 bytes of entropy, written as 24 English BIP39 words; the BIP39 seed uses the empty passphrase;
//! - child seed: HKDF-SHA3-512 (RFC 5869) with salt `Qaspa/WalletPQRoot/v1`, input the 64-byte BIP39 seed and info
//!   `Qaspa/WalletPQChild/v1` || Chain ID (32 bytes) || suite (1 byte) || slot (u32 big-endian), 32 bytes of output;
//! - child key: [`PaymentKey::from_seed`] of that seed, with its unchanged commitment and hedged signer.
//!
//! The wallet resolves the known profile and passes its Chain ID; this module never chooses a network. Errors carry
//! no secret: invalid words, a wrong count or checksum and an unsupported context fail with fixed messages.

use hkdf::Hkdf;
use kaspa_bip32::{Language, Mnemonic};
use kaspa_mldsa::{PAYMENT_SEED_LEN, PAYMENT_SUITE, PaymentKey, payment_commitment};
use rand::{RngCore, rngs::OsRng};
use sha3::Sha3_512;
use thiserror::Error;
use zeroize::Zeroizing;

/// The only derivation version this release reads or writes.
pub const PQ_ROOT_DERIVATION_VERSION: u8 = 1;
pub const PQ_ROOT_ENTROPY_LEN: usize = 32;
pub const PQ_ROOT_WORD_COUNT: usize = 24;
/// Flat namespace, frozen for Testnet: slots `0..PQ_ROOT_SLOT_COUNT`. 0, 1 and 2 are the reusable recovery receive, change and
/// payout slots; 3 and later are ordinary fresh slots.
pub const PQ_ROOT_SLOT_COUNT: u32 = 2048;
pub const PQ_ROOT_RECOVERY_RECEIVE_SLOT: u32 = 0;
pub const PQ_ROOT_RECOVERY_CHANGE_SLOT: u32 = 1;
pub const PQ_ROOT_RECOVERY_PAYOUT_SLOT: u32 = 2;
pub const PQ_ROOT_FIRST_FRESH_SLOT: u32 = 3;

const ROOT_SALT: &[u8] = b"Qaspa/WalletPQRoot/v1";
const CHILD_INFO_PREFIX: &[u8] = b"Qaspa/WalletPQChild/v1";
const CHILD_INFO_LEN: usize = CHILD_INFO_PREFIX.len() + 32 + 1 + 4;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PqRootError {
    #[error("the recovery words are not 24 English BIP39 words with a valid checksum")]
    InvalidWords,
    #[error("root entropy must be {PQ_ROOT_ENTROPY_LEN} bytes")]
    InvalidEntropyLength,
    #[error("root derivation version {0} is not supported (this release supports version {PQ_ROOT_DERIVATION_VERSION})")]
    UnsupportedVersion(u8),
    #[error("payment suite {0} is not supported for root derivation")]
    UnsupportedSuite(u8),
    #[error("payment root derivation is unsupported on this chain; use covered random key batches")]
    UnsupportedChain,
    #[error("slot {0} is outside the supported range 0..{PQ_ROOT_SLOT_COUNT}")]
    SlotOutOfRange(u32),
    #[error("root generation needs Linux x86_64, the supported signing platform")]
    UnsupportedPlatform,
    #[error("OS randomness unavailable; no root was generated")]
    EntropyUnavailable,
    #[error("the derived payment key could not be built")]
    KeyConstruction,
}

pub type Result<T> = std::result::Result<T, PqRootError>;

/// Checked public context of a derivation: version, the exact Chain ID of the wallet's known profile and the suite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PqRootContext {
    chain_id: [u8; 32],
    suite: u8,
}

impl PqRootContext {
    pub fn new(version: u8, chain_id: [u8; 32], suite: u8) -> Result<Self> {
        if version != PQ_ROOT_DERIVATION_VERSION {
            return Err(PqRootError::UnsupportedVersion(version));
        }
        if suite != PAYMENT_SUITE {
            return Err(PqRootError::UnsupportedSuite(suite));
        }
        use kaspa_consensus_core::config::params::PqProfile;
        match PqProfile::from_chain_id(&chain_id) {
            Some(PqProfile::Devnet1 | PqProfile::Testnet2) => Ok(Self { chain_id, suite }),
            _ => Err(PqRootError::UnsupportedChain),
        }
    }

    pub fn chain_id(&self) -> &[u8; 32] {
        &self.chain_id
    }

    pub fn suite(&self) -> u8 {
        self.suite
    }

    fn child_info(&self, slot: u32) -> Result<[u8; CHILD_INFO_LEN]> {
        if slot >= PQ_ROOT_SLOT_COUNT {
            return Err(PqRootError::SlotOutOfRange(slot));
        }
        let mut info = [0u8; CHILD_INFO_LEN];
        let (prefix, rest) = info.split_at_mut(CHILD_INFO_PREFIX.len());
        prefix.copy_from_slice(CHILD_INFO_PREFIX);
        rest[..32].copy_from_slice(&self.chain_id);
        rest[32] = self.suite;
        rest[33..].copy_from_slice(&slot.to_be_bytes());
        Ok(info)
    }
}

/// The root secret: entropy only. No Debug, Clone or Serde; the wallet encrypts [`PqRoot::entropy`] itself.
pub struct PqRoot {
    entropy: Zeroizing<[u8; PQ_ROOT_ENTROPY_LEN]>,
}

impl PqRoot {
    /// A new root from the OS random source of the supported signing platform. Fails, never falls back.
    pub fn generate() -> Result<Self> {
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            return Err(PqRootError::UnsupportedPlatform);
        }
        Self::generate_with(&mut OsRng)
    }

    fn generate_with(rng: &mut impl RngCore) -> Result<Self> {
        let mut entropy = Zeroizing::new([0u8; PQ_ROOT_ENTROPY_LEN]);
        rng.try_fill_bytes(entropy.as_mut_slice()).map_err(|_| PqRootError::EntropyUnavailable)?;
        Ok(Self { entropy })
    }

    pub fn from_entropy(entropy: &[u8]) -> Result<Self> {
        let entropy: [u8; PQ_ROOT_ENTROPY_LEN] = entropy.try_into().map_err(|_| PqRootError::InvalidEntropyLength)?;
        Ok(Self { entropy: Zeroizing::new(entropy) })
    }

    /// Accepts exactly 24 lowercase English BIP39 words with a valid checksum, separated by any run of ASCII
    /// whitespace (leading and trailing whitespace ignored). Uppercase, other characters and 12-word phrases refuse.
    pub fn from_words(words: &str) -> Result<Self> {
        let canonical = canonical_words(words)?;
        let mnemonic = Mnemonic::new(canonical.as_str(), Language::English).map_err(|_| PqRootError::InvalidWords)?;
        Self::from_entropy(mnemonic.entropy())
    }

    /// The 24 words, single-space separated, for one explicit display to the user.
    pub fn words(&self) -> Result<Zeroizing<String>> {
        let mnemonic = Mnemonic::from_entropy(self.entropy.to_vec(), Language::English).map_err(|_| PqRootError::InvalidWords)?;
        Ok(Zeroizing::new(mnemonic.phrase().to_owned()))
    }

    /// Borrow the entropy for the wallet's authenticated encryption only.
    pub fn entropy(&self) -> &[u8; PQ_ROOT_ENTROPY_LEN] {
        &self.entropy
    }

    /// One derivation session: the BIP39 seed (2,048 PBKDF2 rounds) is computed once for many children.
    pub fn session(&self, context: PqRootContext) -> Result<PqRootSession> {
        let mnemonic = Mnemonic::from_entropy(self.entropy.to_vec(), Language::English).map_err(|_| PqRootError::InvalidWords)?;
        let seed = mnemonic.to_seed("");
        Ok(PqRootSession { seed: Zeroizing::new(*seed.as_bytes()), context })
    }
}

/// A BIP39 seed held for a bounded run of child derivations, wiped on drop.
pub struct PqRootSession {
    seed: Zeroizing<[u8; 64]>,
    context: PqRootContext,
}

impl PqRootSession {
    pub fn context(&self) -> &PqRootContext {
        &self.context
    }

    /// The 32-byte payment seed of `slot`; the range is checked before any derivation work.
    pub fn child_seed(&self, slot: u32) -> Result<Zeroizing<[u8; PAYMENT_SEED_LEN]>> {
        let info = self.context.child_info(slot)?;
        let mut child = Zeroizing::new([0u8; PAYMENT_SEED_LEN]);
        Hkdf::<Sha3_512>::new(Some(ROOT_SALT), self.seed.as_slice())
            .expand(&info, child.as_mut_slice())
            .map_err(|_| PqRootError::KeyConstruction)?;
        Ok(child)
    }

    pub fn child_key(&self, slot: u32) -> Result<PaymentKey> {
        PaymentKey::from_seed(self.child_seed(slot)?.as_slice()).map_err(|_| PqRootError::KeyConstruction)
    }

    /// The canonical compact commitment of the child key at `slot`.
    pub fn child_commitment(&self, slot: u32) -> Result<[u8; 32]> {
        payment_commitment(self.child_key(slot)?.public_key().as_bytes()).map_err(|_| PqRootError::KeyConstruction)
    }
}

/// Built inside a zeroizing buffer from the first word on, so a refusal after 23 correct words wipes them too.
fn canonical_words(words: &str) -> Result<Zeroizing<String>> {
    let mut canonical = Zeroizing::new(String::with_capacity(words.len()));
    let mut count = 0;
    for word in words.split_ascii_whitespace() {
        if !word.bytes().all(|b| b.is_ascii_lowercase()) {
            return Err(PqRootError::InvalidWords);
        }
        if count > 0 {
            canonical.push(' ');
        }
        canonical.push_str(word);
        count += 1;
    }
    if count != PQ_ROOT_WORD_COUNT {
        return Err(PqRootError::InvalidWords);
    }
    Ok(canonical)
}

#[cfg(test)]
mod tests;
