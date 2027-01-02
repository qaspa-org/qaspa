//!
//! The optional PQ root of a payment inventory (docs/product/execution/PQ_ROOT_WALLET_PLAN.md A3): the 24-word root's
//! entropy, the derivation descriptor it is bound to, its custody coverage, its mode and the slot of every derived
//! key the inventory retains. Derivation version 1 is frozen for Testnet
//! (docs/product/details/WALLET_PQ_ROOT_V1.md).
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
    pub(crate) fn new(root: &PqRoot, context: &PqRootContext, mode: RootMode) -> Self {
        let mut entropy = Box::new([0u8; 32]);
        entropy.copy_from_slice(root.entropy());
        Self {
            derivation_version: kaspa_wallet_keys::pq_payment_derivation::PQ_ROOT_DERIVATION_VERSION,
            chain: *context.chain_id(),
            suite: context.suite(),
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

    /// Whether `root` (e.g. from re-entered words) is this root's secret.
    pub(crate) fn matches(&self, root: &PqRoot) -> bool {
        self.entropy.as_slice() == root.entropy().as_slice()
    }

    /// The words of a pending root (normal, not yet confirmed), for an explicit re-display after an interrupted
    /// creation. Once the root is confirmed, or in recovery mode, they are never shown again.
    pub(crate) fn pending_words(&self) -> Result<zeroize::Zeroizing<String>> {
        if self.mode != RootMode::Normal || self.coverage.is_some() {
            return Err(Error::custom("the recovery words are shown only while a new root awaits confirmation"));
        }
        PqRoot::from_entropy(self.entropy.as_slice()).and_then(|root| root.words()).map_err(root_error)
    }

    /// A normal root with custody coverage derives fresh ordinary slots; pending and recovery-mode roots do not.
    pub fn issues_fresh_slots(&self) -> bool {
        self.mode == RootMode::Normal && self.coverage.is_some()
    }

    /// A confirmed normal root whose every ordinary slot has been issued.
    pub fn is_exhausted(&self) -> bool {
        self.issues_fresh_slots() && self.next_slot >= PQ_ROOT_SLOT_COUNT
    }

    /// Whether confirming this root now acknowledges reusing its recovery addresses (recovery mode, or an exhausted
    /// normal root, which that confirmation moves to recovery mode). The user is told so before entering the words.
    pub fn confirmation_acknowledges_reuse(&self) -> bool {
        self.mode == RootMode::Recovery || self.is_exhausted()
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
        assert_eq!(bytes[4..8], Payload::STORAGE_VERSION.to_le_bytes());
        // the same inventory as version 4 wrote it: operations carry no source field, the root is still present
        let mut v4 = bytes.clone();
        v4[4..8].copy_from_slice(&Payload::LAST_PRE_SOURCE_VERSION.to_le_bytes());
        let previous = Payload::try_from_slice(&v4).unwrap().payment_keys.clone();
        assert!(previous.root().is_some());
        assert_eq!(previous.keys().len(), 5);
        // and as version 3 wrote it: the inventory without its trailing optional root
        let root_bytes = borsh::to_vec(&inventory.root).unwrap().len();
        let mut v3 = bytes.clone();
        v3[4..8].copy_from_slice(&3u32.to_le_bytes());
        v3.truncate(v3.len() - root_bytes);
        let old = Payload::try_from_slice(&v3).unwrap().payment_keys.clone();
        assert!(old.root().is_none());
        assert_eq!(old.keys().len(), 5);
        bytes[4..8].copy_from_slice(&(Payload::STORAGE_VERSION + 1).to_le_bytes());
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

    fn created() -> PaymentKeyInventory {
        let mut inventory = PaymentKeyInventory::default();
        inventory.create_root(&test_root(), &chain()).unwrap();
        inventory
    }

    fn slot_of(inventory: &PaymentKeyInventory, commitment: &[u8; 32]) -> u32 {
        inventory.root().unwrap().slots().iter().find(|a| &a.commitment == commitment).unwrap().slot
    }

    #[test]
    fn a_pending_root_issues_nothing_until_its_words_are_confirmed() {
        let mut inventory = created();
        let words = test_root().words().unwrap();
        assert_eq!(*inventory.root().unwrap().pending_words().unwrap(), *words);
        let err = inventory.reserve(KeyRole::Receive, "receive:a").err().unwrap().to_string();
        assert!(err.contains("not confirmed"), "{err}");
        assert!(inventory.keys().is_empty(), "nothing derived while pending");
        let other = PqRoot::from_entropy(&[0x5b; 32]).unwrap().words().unwrap();
        let short = words.rsplit_once(' ').unwrap().0.to_owned();
        for (entered, statement, expected) in [
            (other.as_str(), "kept offline", "not this wallet's root"),
            (short.as_str(), "kept offline", "24 English BIP39 words"),
            (words.as_str(), " ", "custody statement"),
        ] {
            let before = borsh::to_vec(&inventory).unwrap();
            let err = inventory.confirm_root(entered, statement, 1).err().unwrap().to_string();
            assert!(err.contains(expected), "{err}");
            assert_eq!(borsh::to_vec(&inventory).unwrap(), before);
        }
        inventory.confirm_root(&format!("  {}\n", words.as_str()), "paper copy in a safe", 7).unwrap();
        let coverage = inventory.root().unwrap().coverage().unwrap();
        assert_eq!((coverage.confirmed_at_ms, coverage.custody.statement.as_str()), (7, "paper copy in a safe"));
        assert!(inventory.root().unwrap().pending_words().is_err(), "never shown again once confirmed");
    }

    #[test]
    fn a_confirmed_root_derives_ordinary_slots_on_demand() {
        let mut inventory = created();
        inventory.confirm_root(&test_root().words().unwrap(), "kept offline", 1).unwrap();
        let a = inventory.reserve(KeyRole::Receive, "receive:a").unwrap().commitment;
        assert_eq!(inventory.reserve(KeyRole::Receive, "receive:a").unwrap().commitment, a, "same operation, same key");
        let b = inventory.reserve(KeyRole::Receive, "receive:b").unwrap().commitment;
        let change = inventory.reserve(KeyRole::Change, "op-1").unwrap().commitment;
        let payout = inventory.reserve(KeyRole::Payout, "payout").unwrap().commitment;
        assert_eq!(inventory.reserve(KeyRole::Payout, "payout").unwrap().commitment, payout, "the payout stays stable");
        let slots: Vec<u32> = [a, b, change, payout].iter().map(|c| slot_of(&inventory, c)).collect();
        assert_eq!(slots, [3, 4, 5, 6]);
        let session = inventory.root().unwrap().session().unwrap();
        for (commitment, slot) in [a, b, change, payout].iter().zip(&slots) {
            assert_eq!(session.child_commitment(*slot).unwrap(), *commitment);
        }
        // the recovery slots, even when retained, are never handed out as ordinary fresh addresses
        inventory.materialize_root_slots(&[(0, KeyRole::Receive), (1, KeyRole::Change), (2, KeyRole::Payout)]).unwrap();
        let c = inventory.reserve(KeyRole::Receive, "receive:c").unwrap().commitment;
        assert_eq!(slot_of(&inventory, &c), 7);
        assert_eq!(inventory.root().unwrap().next_slot(), 8);
        inventory.validate().unwrap();
        let restored = roundtrip(&inventory);
        restored.validate().unwrap();
        assert_eq!(restored.root().unwrap().slots(), inventory.root().unwrap().slots());
        assert!(restored.root().unwrap().issues_fresh_slots());
    }

    #[test]
    fn roots_and_random_keys_never_mix() {
        let mut rooted = created();
        let err = rooted.generate_batch_with(&chain(), &[(KeyRole::Receive, 1)], || unreachable!()).err().unwrap().to_string();
        assert!(err.contains("derives its payment keys from its root"), "{err}");
        let mut random = crate::storage::payment_keys::capacity_fixture(1, 0);
        let err = random.create_root(&test_root(), &chain()).err().unwrap().to_string();
        assert!(err.contains("only in an empty wallet"), "{err}");
        assert!(random.root().is_none());
        let mut twice = created();
        assert!(twice.create_root(&test_root(), &chain()).is_err());
    }

    #[test]
    fn recovery_mode_and_exhaustion_issue_nothing_new_but_keep_existing_reservations() {
        let mut inventory = created();
        inventory.confirm_root(&test_root().words().unwrap(), "kept offline", 1).unwrap();
        let held = inventory.reserve(KeyRole::Receive, "receive:a").unwrap().commitment;
        let mut exhausted = inventory.clone();
        exhausted.root.as_mut().unwrap().next_slot = PQ_ROOT_SLOT_COUNT;
        let err = exhausted.reserve(KeyRole::Receive, "receive:z").err().unwrap().to_string();
        assert!(err.contains("every ordinary slot") && err.contains("stay"), "{err}");
        assert_eq!(exhausted.reserve(KeyRole::Receive, "receive:a").unwrap().commitment, held);
        inventory.retire_fresh_keys();
        assert!(inventory.root().unwrap().coverage().is_none(), "a copy is acknowledged anew");
        let err = inventory.reserve(KeyRole::Receive, "receive:new").err().unwrap().to_string();
        assert!(err.contains("recovery mode"), "{err}");
        assert_eq!(inventory.reserve(KeyRole::Receive, "receive:a").unwrap().commitment, held);
        // A6: confirming a recovery-mode root acknowledges reuse; it never re-enables fresh issuance
        inventory.confirm_root(&test_root().words().unwrap(), "reuse acknowledged", 2).unwrap();
        assert!(!inventory.root().unwrap().issues_fresh_slots());
    }

    #[test]
    fn words_only_recovery_retains_the_whole_range_and_issues_nothing() {
        let words = test_root().words().unwrap();
        let mut inventory = PaymentKeyInventory::default();
        let other = PqRoot::from_entropy(&[0x5b; 32]).unwrap().words().unwrap();
        let short = words.rsplit_once(' ').unwrap().0.to_owned();
        assert!(inventory.restore_root(&short, &chain()).is_err());
        assert!(inventory.is_empty(), "a refused restore writes nothing");
        assert_eq!(inventory.restore_root(&words, &chain()).unwrap(), PQ_ROOT_SLOT_COUNT as usize);
        let root = inventory.root().unwrap();
        assert_eq!((root.mode(), root.slots().len()), (RootMode::Recovery, PQ_ROOT_SLOT_COUNT as usize));
        assert!(inventory.keys().iter().all(|k| k.state() == &KeyState::Retired), "no recovered slot is fresh");
        let session = root.session().unwrap();
        for (slot, role) in [
            (0, KeyRole::Receive),
            (1, KeyRole::Change),
            (2, KeyRole::Payout),
            (3, KeyRole::Recovered),
            (1024, KeyRole::Recovered),
            (PQ_ROOT_SLOT_COUNT - 1, KeyRole::Recovered),
        ] {
            let commitment = root.slots().iter().find(|a| a.slot == slot).unwrap().commitment;
            assert_eq!(session.child_commitment(slot).unwrap(), commitment);
            assert_eq!(inventory.find_key(&commitment).unwrap().role, role);
        }
        inventory.validate().unwrap();
        assert!(
            inventory.batches().iter().all(|b| inventory.batch_keys(b.id).count() <= crate::storage::payment_keys::MAX_BATCH_KEYS)
        );
        let err = inventory.reserve(KeyRole::Receive, "receive:new").err().unwrap().to_string();
        assert!(err.contains("recovery mode"), "{err}");
        assert_eq!(inventory.materialize_root_range().unwrap(), 0, "a second pass adds nothing");
        let mut busy = created();
        assert!(busy.restore_root(&other, &chain()).is_err(), "never into a wallet that holds a root or keys");
        assert_eq!(roundtrip(&inventory).keys().len(), PQ_ROOT_SLOT_COUNT as usize);
    }

    #[test]
    fn a_stale_full_backup_keeps_its_records_and_gains_the_missing_slots() {
        let mut inventory = created();
        inventory.confirm_root(&test_root().words().unwrap(), "kept offline", 1).unwrap();
        let a = inventory.reserve(KeyRole::Receive, "receive:a").unwrap().commitment;
        let a_batch = inventory.find_key(&a).unwrap().batch;
        inventory.retire_fresh_keys(); // what an import does first
        let added = inventory.materialize_root_range().unwrap();
        assert_eq!(added, PQ_ROOT_SLOT_COUNT as usize - 1);
        let kept = inventory.find_key(&a).unwrap();
        assert_eq!((kept.batch, kept.state(), kept.role), (a_batch, &KeyState::Allocated("receive:a".into()), KeyRole::Receive));
        assert_eq!(inventory.keys().iter().filter(|k| k.state() == &KeyState::Fresh).count(), 0);
        inventory.validate().unwrap();
        let mut normal = created();
        assert!(normal.materialize_root_range().is_err(), "a normal root is never materialized over its range");
    }

    #[test]
    fn an_acknowledged_recovery_reuses_its_recovery_slots_and_binds_change() {
        use kaspa_consensus_core::{subnets::SUBNETWORK_ID_NATIVE, tx::*};
        let words = test_root().words().unwrap();
        let mut inventory = PaymentKeyInventory::default();
        inventory.restore_root(&words, &chain()).unwrap();
        assert!(!inventory.recovery_ready());
        let err = inventory.reserve(KeyRole::Receive, "receive:a").err().unwrap().to_string();
        assert!(err.contains("pq root confirm"), "{err}");
        let other = PqRoot::from_entropy(&[0x5b; 32]).unwrap().words().unwrap();
        assert!(inventory.confirm_root(&other, "reuse", 1).is_err());
        inventory.confirm_root(&words, "reuse acknowledged; words on paper", 1).unwrap();
        assert!(inventory.recovery_ready() && !inventory.root().unwrap().issues_fresh_slots());
        let slots = inventory.root().unwrap().slots().to_vec();
        let designated = |slot: u32| slots.iter().find(|a| a.slot == slot).unwrap().commitment;
        let (receive, change, payout) = (designated(0), designated(1), designated(2));
        let keys_before = inventory.keys().len();
        for op in ["receive:a", "receive:b"] {
            assert_eq!(inventory.reserve(KeyRole::Receive, op).unwrap().commitment, receive);
        }
        assert_eq!(inventory.reserve(KeyRole::Payout, "payout").unwrap().commitment, payout);
        assert_eq!(inventory.keys().len(), keys_before, "nothing new is derived");
        assert!(inventory.keys().iter().all(|k| k.state() != &KeyState::Fresh));
        // two ordinary payments each bind the one designated change key
        let tx = |n: u8| {
            let input = TransactionInput::new(TransactionOutpoint::new(kaspa_hashes::Hash::from_bytes([n; 32]), 0), vec![], 0, 1);
            Transaction::new(0, vec![input], vec![], 0, SUBNETWORK_ID_NATIVE, 0, vec![])
        };
        let input = |n: u8| crate::storage::payment_keys::ReservedInput {
            transaction_id: [n; 32],
            index: 0,
            amount: 1000,
            commitment: receive,
        };
        for (n, id) in [(1u8, "p1"), (2, "p2")] {
            let address = inventory.begin_operation(id, &chain(), "qaspa:dest", 100, 10).unwrap();
            assert_eq!(address.payload.as_slice(), change.as_slice());
            let wrong = designated(5); // a recovered key of another slot is never change
            assert!(inventory.attach_signed(id, vec![input(n)], Some((wrong, 5)), 1, tx(n)).is_err());
            assert!(inventory.attach_signed(id, vec![input(n)], Some((receive, 5)), 1, tx(n)).is_err(), "receive is not change");
            inventory.attach_signed(id, vec![input(n)], Some((change, 5)), 1, tx(n)).unwrap();
        }
        assert!(inventory.attach_signed("p1", vec![input(1)], Some((change, 5)), 1, tx(1)).is_err(), "signed once");
        let p3 = inventory.begin_operation("p3", &chain(), "qaspa:dest", 100, 10).unwrap();
        assert!(inventory.attach_signed("p3", vec![input(1)], Some((change, 5)), 1, tx(3)).is_err(), "inputs stay reserved");
        assert_eq!(p3.payload.as_slice(), change.as_slice());
        inventory.validate().unwrap();
    }

    /// Review of #162: a send-all is a new payment too and needs the acknowledgement first.
    #[test]
    fn a_recovered_send_all_waits_for_the_acknowledgement() {
        let words = test_root().words().unwrap();
        let mut inventory = PaymentKeyInventory::default();
        inventory.restore_root(&words, &chain()).unwrap();
        let err = inventory.begin_sweep("s1", &chain(), "qaspa:dest", 1000, 10).err().unwrap().to_string();
        assert!(err.contains("pq root confirm"), "{err}");
        assert!(inventory.operations().is_empty(), "nothing recorded");
        inventory.confirm_root(&words, "reuse acknowledged", 1).unwrap();
        inventory.begin_sweep("s1", &chain(), "qaspa:dest", 1000, 10).unwrap();
    }

    /// Review of #162: an exhausted normal root continues through the acknowledged recovery slots, keeping its keys
    /// and operations, and pays with change at slot 1.
    #[test]
    fn an_exhausted_normal_root_continues_through_its_recovery_slots() {
        use kaspa_consensus_core::{subnets::SUBNETWORK_ID_NATIVE, tx::*};
        let words = test_root().words().unwrap();
        let mut inventory = created();
        inventory.confirm_root(&words, "kept offline", 1).unwrap();
        let received = inventory.reserve(KeyRole::Receive, "receive:a").unwrap().commitment;
        inventory.begin_operation("p0", &chain(), "qaspa:dest", 100, 10).unwrap();
        inventory.root.as_mut().unwrap().next_slot = PQ_ROOT_SLOT_COUNT; // every ordinary slot issued
        let err = inventory.reserve(KeyRole::Receive, "receive:z").err().unwrap().to_string();
        assert!(err.contains("pq root confirm"), "{err}");
        inventory.confirm_root(&words, "reuse acknowledged", 2).unwrap();
        let root = inventory.root().unwrap();
        assert_eq!((root.mode(), root.slots().len()), (RootMode::Recovery, PQ_ROOT_SLOT_COUNT as usize));
        assert!(inventory.recovery_ready());
        assert_eq!(inventory.find_key(&received).unwrap().state(), &KeyState::Allocated("receive:a".into()), "kept");
        assert!(inventory.operation("p0").is_ok(), "the journal is kept");
        let slots = inventory.root().unwrap().slots().to_vec();
        let at = |slot: u32| slots.iter().find(|a| a.slot == slot).unwrap().commitment;
        let change = inventory.begin_operation("p1", &chain(), "qaspa:dest", 100, 10).unwrap();
        assert_eq!(change.payload.as_slice(), at(1).as_slice());
        let input = TransactionInput::new(TransactionOutpoint::new(kaspa_hashes::Hash::from_bytes([9; 32]), 0), vec![], 0, 1);
        let tx = Transaction::new(0, vec![input], vec![], 0, SUBNETWORK_ID_NATIVE, 0, vec![]);
        let reserved =
            crate::storage::payment_keys::ReservedInput { transaction_id: [9; 32], index: 0, amount: 1000, commitment: received };
        inventory.attach_signed("p1", vec![reserved], Some((at(1), 5)), 1, tx).unwrap();
        inventory.validate().unwrap();
    }

    /// Review of #162: after the acknowledgement `pq payout` is the designated recovery payout; a payout configured
    /// earlier (kept in a backup) stays owned and watched but is not handed out.
    #[test]
    fn an_acknowledged_recovery_hands_out_its_recovery_payout() {
        let words = test_root().words().unwrap();
        let mut inventory = created();
        inventory.confirm_root(&words, "kept offline", 1).unwrap();
        let earlier = inventory.reserve(KeyRole::Payout, "payout").unwrap().commitment;
        inventory.retire_fresh_keys(); // what an export copy / import does
        inventory.materialize_root_range_if_recovery().unwrap();
        inventory.confirm_root(&words, "reuse acknowledged", 2).unwrap();
        let slots = inventory.root().unwrap().slots().to_vec();
        let designated = slots.iter().find(|a| a.slot == 2).unwrap().commitment;
        assert_ne!(earlier, designated);
        assert_eq!(inventory.reserve(KeyRole::Payout, "payout").unwrap().commitment, designated);
        assert_eq!(inventory.find_key(&earlier).unwrap().state(), &KeyState::Allocated("payout".into()), "still owned");
        assert!(inventory.addresses().unwrap().iter().any(|(_, k)| k.commitment == earlier), "still watched");
    }

    /// Second review of #162: what the CLI warns about before the words is what the confirmation then does.
    #[test]
    fn the_reuse_warning_matches_what_the_confirmation_does() {
        let words = test_root().words().unwrap();
        let mut inventory = created();
        assert!(!inventory.root().unwrap().confirmation_acknowledges_reuse(), "a pending root");
        assert_eq!(inventory.confirm_root(&words, "kept offline", 1).unwrap(), RootMode::Normal);
        assert!(!inventory.root().unwrap().confirmation_acknowledges_reuse(), "a normal root with slots left");
        inventory.root.as_mut().unwrap().next_slot = PQ_ROOT_SLOT_COUNT;
        assert!(inventory.root().unwrap().confirmation_acknowledges_reuse(), "still Normal, but exhausted");
        assert_eq!(inventory.confirm_root(&words, "reuse acknowledged", 2).unwrap(), RootMode::Recovery);
        assert!(inventory.root().unwrap().confirmation_acknowledges_reuse());
        let mut restored = PaymentKeyInventory::default();
        restored.restore_root(&words, &chain()).unwrap();
        assert!(restored.root().unwrap().confirmation_acknowledges_reuse());
        assert_eq!(restored.confirm_root(&words, "reuse acknowledged", 1).unwrap(), RootMode::Recovery);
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
