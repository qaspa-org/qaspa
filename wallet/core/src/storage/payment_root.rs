//!
//! The optional PQ root of a payment inventory (docs/product/execution/PQ_ROOT_WALLET_PLAN.md A3): the 24-word root's
//! entropy, the derivation descriptor it is bound to, its custody coverage, its mode and the slot of every derived
//! key the inventory retains. Candidate, not frozen: no command creates a root yet (A4) and no address of a root is
//! exposed.
//!
//! The derived keys stay ordinary [`PaymentKeyRecord`]s, so signing and scanning are unchanged; the root is the
//! recovery authority and each retained child is a verified derivative of it, checked on every load.
//!

use crate::imports::*;
use crate::storage::payment_keys::{Custody, KeyRole, PaymentKeyRecord, prefix_for_chain};
use kaspa_wallet_keys::pq_payment_derivation::{
    PQ_ROOT_FIRST_FRESH_SLOT, PQ_ROOT_RECOVERY_CHANGE_SLOT, PQ_ROOT_RECOVERY_PAYOUT_SLOT, PQ_ROOT_RECOVERY_RECEIVE_SLOT,
    PQ_ROOT_SLOT_COUNT, PqRoot, PqRootContext, PqRootSession,
};
use zeroize::Zeroize;

/// What the root may still issue. Pending (no coverage yet) is not a separate mode: it is `Normal` without coverage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, BorshSerialize, BorshDeserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RootMode {
    /// the machine-generated root of this wallet: fresh slots are issued in order once the root is covered
    Normal,
    /// an imported root or a copy of one (a restore, an export): which slots were issued after it is unknown, so no
    /// fresh slot is ever issued again; only the three designated recovery slots may be reused (plan §2.3)
    Recovery,
}

/// The user confirmed the recovery words against this root and stated that they are kept outside this device. A
/// statement, not a proof of storage; it is never inferred from a file being saved or encrypted.
#[derive(Clone, Debug, PartialEq, Eq, BorshSerialize, BorshDeserialize)]
pub struct RootCoverage {
    pub confirmed_at_ms: u64,
    pub custody: Custody,
}

/// A retained derived key: its slot and the commitment of the key record holding it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, BorshSerialize, BorshDeserialize)]
pub struct SlotAssociation {
    pub slot: u32,
    pub commitment: [u8; 32],
}

#[derive(Clone, BorshSerialize, BorshDeserialize)]
pub struct PaymentRoot {
    pub derivation_version: u8,
    /// the profile's Chain ID; binds an inventory with no key or operation yet
    pub chain: [u8; 32],
    pub suite: u8,
    /// boxed for the same reason as key seeds: moves copy the pointer, not the secret
    entropy: Box<[u8; 32]>,
    pub(crate) mode: RootMode,
    pub(crate) coverage: Option<RootCoverage>,
    /// the next ordinary fresh slot; never decreases, never below [`PQ_ROOT_FIRST_FRESH_SLOT`]
    pub(crate) next_slot: u32,
    pub(crate) slots: Vec<SlotAssociation>,
}

impl std::fmt::Debug for PaymentRoot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PaymentRoot")
            .field("derivation_version", &self.derivation_version)
            .field("chain", &self.chain.as_slice().to_hex())
            .field("suite", &self.suite)
            .field("mode", &self.mode)
            .field("covered", &self.coverage.is_some())
            .field("next_slot", &self.next_slot)
            .field("slots", &self.slots.len())
            .finish_non_exhaustive()
    }
}

impl Drop for PaymentRoot {
    fn drop(&mut self) {
        self.entropy.zeroize();
    }
}

impl Zeroize for PaymentRoot {
    fn zeroize(&mut self) {
        self.entropy.zeroize();
    }
}

fn root_error(err: kaspa_wallet_keys::pq_payment_derivation::PqRootError) -> Error {
    Error::custom(format!("payment root: {err}"))
}

impl PaymentRoot {
    /// A root of this wallet bound to `context`: `Normal`, not yet covered, nothing derived.
    #[cfg_attr(not(test), allow(dead_code))] // A4 creates roots
    pub(crate) fn new(root: &PqRoot, context: &PqRootContext, mode: RootMode) -> Self {
        let mut entropy = Box::new([0u8; 32]);
        entropy.copy_from_slice(root.entropy());
        Self {
            derivation_version: kaspa_wallet_keys::pq_payment_derivation::PQ_ROOT_DERIVATION_VERSION,
            chain: *context.chain_id(),
            suite: kaspa_mldsa::PAYMENT_SUITE,
            entropy,
            mode,
            coverage: None,
            next_slot: PQ_ROOT_FIRST_FRESH_SLOT,
            slots: vec![],
        }
    }

    pub fn mode(&self) -> RootMode {
        self.mode
    }

    pub fn coverage(&self) -> Option<&RootCoverage> {
        self.coverage.as_ref()
    }

    pub fn next_slot(&self) -> u32 {
        self.next_slot
    }

    pub fn slots(&self) -> &[SlotAssociation] {
        &self.slots
    }

    /// Whether `other` holds the same root secret (for tests and import checks; reveals nothing).
    #[cfg_attr(not(test), allow(dead_code))] // A5 compares an imported root with a backup's
    pub(crate) fn has_same_entropy(&self, other: &PaymentRoot) -> bool {
        self.entropy == other.entropy
    }

    /// The checked derivation context; an unknown version or suite refuses here.
    pub fn context(&self) -> Result<PqRootContext> {
        PqRootContext::new(self.derivation_version, self.chain, self.suite).map_err(root_error)
    }

    pub(crate) fn session(&self) -> Result<PqRootSession> {
        PqRoot::from_entropy(self.entropy.as_slice()).map_err(root_error)?.session(self.context()?).map_err(root_error)
    }

    /// The role a slot's key must have: the designated role of a recovery slot, any role for an ordinary slot.
    pub fn designated_role(slot: u32) -> Option<KeyRole> {
        match slot {
            PQ_ROOT_RECOVERY_RECEIVE_SLOT => Some(KeyRole::Receive),
            PQ_ROOT_RECOVERY_CHANGE_SLOT => Some(KeyRole::Change),
            PQ_ROOT_RECOVERY_PAYOUT_SLOT => Some(KeyRole::Payout),
            _ => None,
        }
    }

    /// The descriptor, the counter and every association: each slot in range and unique, each ordinary slot below
    /// the counter, each commitment held by exactly one key record whose seed is the one derived for its slot and
    /// whose role matches a designated slot. Run on every load and import, before anything is written or exposed.
    pub(crate) fn validate(&self, keys: &[PaymentKeyRecord]) -> Result<()> {
        prefix_for_chain(&self.chain)?;
        self.context()?;
        if !(PQ_ROOT_FIRST_FRESH_SLOT..=PQ_ROOT_SLOT_COUNT).contains(&self.next_slot) {
            return Err(Error::custom(format!("payment root counter {} is outside the supported range", self.next_slot)));
        }
        if self.slots.len() > PQ_ROOT_SLOT_COUNT as usize {
            return Err(Error::custom("payment root lists more slots than its range holds"));
        }
        if self.slots.is_empty() {
            return Ok(());
        }
        let session = self.session()?;
        let (mut slots, mut commitments) = (std::collections::HashSet::new(), std::collections::HashSet::new());
        for association in &self.slots {
            let SlotAssociation { slot, commitment } = *association;
            if slot >= PQ_ROOT_SLOT_COUNT || (slot >= PQ_ROOT_FIRST_FRESH_SLOT && slot >= self.next_slot) {
                return Err(Error::custom(format!("payment root slot {slot} is outside its issued range")));
            }
            if !slots.insert(slot) || !commitments.insert(commitment) {
                return Err(Error::custom(format!("payment root slot {slot} or its key appears twice")));
            }
            let mut holders = keys.iter().filter(|key| key.commitment == commitment);
            let (Some(key), None) = (holders.next(), holders.next()) else {
                return Err(Error::custom(format!("payment root slot {slot} has no single retained key")));
            };
            if !key.has_seed(&*session.child_seed(slot).map_err(root_error)?) {
                return Err(Error::custom(format!("the key of payment root slot {slot} is not derived from this root")));
            }
            if Self::designated_role(slot).is_some_and(|role| role != key.role) {
                return Err(Error::custom(format!("payment root recovery slot {slot} holds a {:?} key", key.role)));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::local::Payload;
    use crate::storage::payment_keys::{KeyState, PaymentKeyInventory, pq_profile};
    use kaspa_wallet_keys::pq_payment_derivation::PQ_ROOT_DERIVATION_VERSION;

    fn chain() -> [u8; 32] {
        pq_profile().pq_chain_id.unwrap()
    }

    /// Public disposable test root (the fixture's second root), never funded.
    fn test_root() -> PqRoot {
        PqRoot::from_entropy(&[0x5a; 32]).unwrap()
    }

    fn rooted(slots: &[(u32, KeyRole)]) -> PaymentKeyInventory {
        let context = PqRootContext::new(PQ_ROOT_DERIVATION_VERSION, chain(), kaspa_mldsa::PAYMENT_SUITE).unwrap();
        let mut inventory = PaymentKeyInventory::default();
        inventory.set_root(PaymentRoot::new(&test_root(), &context, RootMode::Normal)).unwrap();
        if !slots.is_empty() {
            inventory.materialize_root_slots(slots).unwrap();
        }
        inventory.validate().unwrap();
        inventory
    }

    fn roundtrip(inventory: &PaymentKeyInventory) -> PaymentKeyInventory {
        let mut payload = Payload::new(vec![], vec![], vec![]);
        payload.payment_keys = inventory.clone();
        Payload::try_from_slice(&borsh::to_vec(&payload).unwrap()).unwrap().payment_keys.clone()
    }

    fn standard_slots() -> Vec<(u32, KeyRole)> {
        vec![(0, KeyRole::Receive), (1, KeyRole::Change), (2, KeyRole::Payout), (3, KeyRole::Receive), (9, KeyRole::Change)]
    }

    #[test]
    fn a_root_with_derived_keys_survives_the_v4_payload_and_validates() {
        let inventory = rooted(&standard_slots());
        let root = inventory.root().unwrap();
        assert_eq!((root.mode(), root.coverage(), root.next_slot(), root.slots().len()), (RootMode::Normal, None, 10, 5));
        let session = root.session().unwrap();
        for association in root.slots() {
            let key = inventory.find_key(&association.commitment).unwrap();
            assert_eq!(key.commitment, session.child_commitment(association.slot).unwrap());
            assert_eq!(key.state(), &KeyState::Fresh);
            assert!(!inventory.batch(key.batch).unwrap().is_covered(), "root keys are not usable before A4 coverage");
        }
        let restored = roundtrip(&inventory);
        restored.validate().unwrap();
        let again = restored.root().unwrap();
        assert_eq!((again.mode(), again.next_slot(), again.slots()), (RootMode::Normal, 10, root.slots()));
        assert!(again.has_same_entropy(root));
        assert_eq!(restored.keys().len(), 5);
    }

    #[test]
    fn an_empty_inventory_with_a_root_is_bound_to_its_chain() {
        let inventory = rooted(&[]);
        assert!(!inventory.is_empty());
        inventory.ensure_chain(&chain()).unwrap();
        let testnet = kaspa_consensus_core::config::params::PqProfile::Testnet2.params().pq_chain_id.unwrap();
        assert!(inventory.ensure_chain(&testnet).is_err());
        assert!(roundtrip(&inventory).ensure_chain(&testnet).is_err());
    }

    #[test]
    fn version_3_reads_without_a_root_and_newer_versions_refuse() {
        let inventory = rooted(&standard_slots());
        let mut payload = Payload::new(vec![], vec![], vec![]);
        payload.payment_keys = inventory.clone();
        let mut bytes = borsh::to_vec(&payload).unwrap();
        assert_eq!(bytes[4..8], 4u32.to_le_bytes());
        // the same payload as version 3 wrote it: the inventory without its trailing optional root
        let root_bytes = borsh::to_vec(&inventory.root).unwrap().len();
        let mut v3 = bytes.clone();
        v3[4..8].copy_from_slice(&3u32.to_le_bytes());
        v3.truncate(v3.len() - root_bytes);
        let old = Payload::try_from_slice(&v3).unwrap().payment_keys.clone();
        assert!(old.root().is_none());
        assert_eq!(old.keys().len(), 5);
        bytes[4..8].copy_from_slice(&5u32.to_le_bytes());
        assert!(Payload::try_from_slice(&bytes).is_err(), "a future payload is refused, never read partially");
    }

    #[test]
    fn inconsistent_roots_refuse_on_load() {
        let good = rooted(&standard_slots());
        let mut cases: Vec<(&str, PaymentKeyInventory)> = vec![];
        let mut c = good.clone();
        c.root.as_mut().unwrap().derivation_version = 2;
        cases.push(("not supported", c));
        let mut c = good.clone();
        c.root.as_mut().unwrap().suite = 2;
        cases.push(("not supported", c));
        let mut c = good.clone();
        c.root.as_mut().unwrap().chain = [7; 32];
        cases.push(("unsupported payment chain", c));
        let mut c = good.clone();
        c.root.as_mut().unwrap().next_slot = 2;
        cases.push(("counter", c));
        let mut c = good.clone();
        c.root.as_mut().unwrap().next_slot = PQ_ROOT_SLOT_COUNT + 1;
        cases.push(("counter", c));
        let mut c = good.clone();
        c.root.as_mut().unwrap().next_slot = 9; // slot 9 is retained but would be above the counter
        cases.push(("issued range", c));
        let mut c = good.clone();
        let first = c.root.as_ref().unwrap().slots[0];
        c.root.as_mut().unwrap().slots.push(first);
        cases.push(("twice", c));
        let mut c = good.clone();
        c.root.as_mut().unwrap().slots[3].slot = 4; // slot 3's key listed under slot 4
        cases.push(("not derived from this root", c));
        let mut c = good.clone();
        c.root.as_mut().unwrap().slots[0].commitment = [9; 32];
        cases.push(("no single retained key", c));
        let mut c = good.clone();
        *c.root.as_mut().unwrap().entropy = [0x5b; 32]; // another root under the same associations
        cases.push(("not derived from this root", c));
        let mut c = good.clone();
        let (a, b) = (c.root.as_ref().unwrap().slots[0].commitment, c.root.as_ref().unwrap().slots[1].commitment);
        c.root.as_mut().unwrap().slots[0].commitment = b; // receive slot 0 pointing at the change key
        c.root.as_mut().unwrap().slots[1].commitment = a;
        cases.push(("not derived from this root", c));
        for (expected, inventory) in cases {
            let err = inventory.validate().expect_err(expected).to_string();
            assert!(err.contains(expected), "{expected}: {err}");
            let err = roundtrip(&inventory).validate().expect_err(expected).to_string();
            assert!(err.contains(expected), "after the payload {expected}: {err}");
        }
    }

    #[test]
    fn materializing_refuses_before_changing_anything() {
        let mut inventory = rooted(&standard_slots());
        let before = borsh::to_vec(&inventory).unwrap();
        for slots in [
            vec![(0, KeyRole::Receive)],                         // already retained
            vec![(1, KeyRole::Receive)],                         // a recovery slot with another role
            vec![(PQ_ROOT_SLOT_COUNT, KeyRole::Receive)],        // outside the range
            vec![(20, KeyRole::Receive), (20, KeyRole::Change)], // twice in one call
            vec![],
        ] {
            assert!(inventory.materialize_root_slots(&slots).is_err(), "{slots:?}");
            assert_eq!(borsh::to_vec(&inventory).unwrap(), before, "{slots:?} changed the inventory");
        }
        inventory.materialize_root_slots(&[(PQ_ROOT_SLOT_COUNT - 1, KeyRole::Receive)]).unwrap();
        assert_eq!(inventory.root().unwrap().next_slot(), PQ_ROOT_SLOT_COUNT, "the counter reaches the end, never wraps");
        inventory.validate().unwrap();
        let mut second = inventory.clone();
        assert!(second.set_root(inventory.root().unwrap().clone()).is_err(), "one root per wallet");
        let mut without = PaymentKeyInventory::default();
        assert!(without.materialize_root_slots(&[(3, KeyRole::Receive)]).is_err());
    }

    #[test]
    fn a_restored_or_exported_copy_is_in_recovery_mode() {
        let mut inventory = rooted(&standard_slots());
        inventory.retire_fresh_keys();
        let root = inventory.root().unwrap();
        assert_eq!((root.mode(), root.next_slot()), (RootMode::Recovery, 10), "the counter is kept, never reset");
        assert!(inventory.keys().iter().all(|k| k.state() == &KeyState::Retired));
        assert_eq!(roundtrip(&inventory).root().unwrap().mode(), RootMode::Recovery);
    }

    #[test]
    fn debug_output_names_no_secret() {
        let inventory = rooted(&standard_slots());
        let text = format!("{:?} {:?}", inventory.root().unwrap(), inventory);
        let words = test_root().words().unwrap();
        for secret in [words.split(' ').next().unwrap().to_string(), "5a5a5a5a".into(), "[90, 90".into()] {
            assert!(!text.contains(&secret), "debug output contains {secret}");
        }
    }
}
