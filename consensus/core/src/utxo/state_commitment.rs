//! Canonical T32 state commitment for an explicitly selected qualification profile.
//!
//! Keys are transaction-ID bytes followed by an LE32 index; tree bits are MSB-first within
//! each key byte. BLAKE2b-256 domains use the existing public-keyed domain convention.
//! This module neither selects a network nor changes any existing header interpretation.

use crate::{
    tx::{TransactionOutpoint, UtxoEntry},
    utxo::utxo_diff::ImmutableUtxoDiff,
};
use kaspa_hashes::{
    HASH_SIZE, Hash, HasherBase, QaspaUtxoBranchT32Hash, QaspaUtxoEmptyT32Hash, QaspaUtxoLeafT32Hash, QaspaUtxoRootT32Hash,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const TREE_KEY_BYTES: usize = HASH_SIZE + size_of::<u32>();
pub const TREE_KEY_BITS: u16 = (TREE_KEY_BYTES * 8) as u16;
pub const T32_SCHEME_NAME: &str = "canonical-patricia-blake2b256-v1";
pub const UTXO_RECORD_CODEC_NAME: &str = "outpoint-daa-amount-coinbase-script-v1";

/// In-process bounded import state. The peer still sends the existing UTXO record chunks;
/// the selected local profile chooses which accumulator is permitted.
#[derive(Clone, Debug)]
pub enum ImportedUtxoState {
    MuHash(Box<kaspa_muhash::MuHash>),
    T32 { pruning_point: Hash, root: TreeRoot },
}

impl From<kaspa_muhash::MuHash> for ImportedUtxoState {
    fn from(multiset: kaspa_muhash::MuHash) -> Self {
        Self::MuHash(Box::new(multiset))
    }
}

impl ImportedUtxoState {
    pub fn scheme(&self) -> StateCommitmentScheme {
        match self {
            Self::MuHash(_) => StateCommitmentScheme::MuHash,
            Self::T32 { .. } => StateCommitmentScheme::CanonicalT32V1,
        }
    }

    pub fn finalize(&mut self) -> Hash {
        match self {
            Self::MuHash(multiset) => multiset.finalize(),
            Self::T32 { root, .. } => root.commitment(),
        }
    }
}

/// A fixed descriptor for known implementations, not a user-supplied algorithm registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateCommitmentScheme {
    MuHash,
    CanonicalT32V1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateCommitmentDescriptor {
    pub scheme: &'static str,
    pub record_codec: &'static str,
    pub digest_bytes: usize,
}

impl StateCommitmentScheme {
    pub const fn descriptor(self) -> StateCommitmentDescriptor {
        StateCommitmentDescriptor {
            scheme: match self {
                Self::MuHash => "muhash3072-blake2b256",
                Self::CanonicalT32V1 => T32_SCHEME_NAME,
            },
            record_codec: UTXO_RECORD_CODEC_NAME,
            digest_bytes: HASH_SIZE,
        }
    }
}

/// Storage metadata for one complete tree. Its exposed commitment also authenticates the count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeRoot {
    pub node: Hash,
    pub records: u64,
}

impl Default for TreeRoot {
    fn default() -> Self {
        Self::empty()
    }
}

impl TreeRoot {
    pub fn empty() -> Self {
        Self { node: empty_node_hash(), records: 0 }
    }

    pub fn commitment(self) -> Hash {
        let mut hasher = QaspaUtxoRootT32Hash::new();
        hasher.update(self.records.to_le_bytes()).update(self.node);
        hasher.finalize()
    }

    pub fn has_valid_empty_encoding(self) -> bool {
        (self.records == 0) == (self.node == empty_node_hash())
    }
}

/// Full leaf preimages are immutable index material; the existing UTXO map remains the monetary authority.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TreeNode {
    Leaf { outpoint: TransactionOutpoint, entry: UtxoEntry },
    Branch { split_bit: u16, left: Hash, right: Hash },
}

impl TreeNode {
    pub fn hash(&self) -> Hash {
        match self {
            Self::Leaf { outpoint, entry } => {
                let mut hasher = QaspaUtxoLeafT32Hash::new();
                write_record(&mut hasher, outpoint, entry);
                hasher.finalize()
            }
            Self::Branch { split_bit, left, right } => {
                let mut hasher = QaspaUtxoBranchT32Hash::new();
                hasher.update(split_bit.to_le_bytes()).update(left).update(right);
                hasher.finalize()
            }
        }
    }

    pub fn children(&self) -> Option<[Hash; 2]> {
        match self {
            Self::Leaf { .. } => None,
            Self::Branch { left, right, .. } => Some([*left, *right]),
        }
    }

    pub fn has_valid_shape(&self) -> bool {
        match self {
            Self::Leaf { .. } => true,
            Self::Branch { split_bit, left, right } => {
                *split_bit < TREE_KEY_BITS && left != right && *left != empty_node_hash() && *right != empty_node_hash()
            }
        }
    }
}

pub fn empty_node_hash() -> Hash {
    QaspaUtxoEmptyT32Hash::new().finalize()
}

pub fn outpoint_key(outpoint: &TransactionOutpoint) -> [u8; TREE_KEY_BYTES] {
    let mut key = [0; TREE_KEY_BYTES];
    key[..HASH_SIZE].copy_from_slice(&outpoint.transaction_id.as_bytes());
    key[HASH_SIZE..].copy_from_slice(&outpoint.index.to_le_bytes());
    key
}

pub fn key_bit(key: &[u8; TREE_KEY_BYTES], bit: u16) -> Option<bool> {
    if bit >= TREE_KEY_BITS {
        return None;
    }
    Some(key[usize::from(bit / 8)] & (0x80 >> (bit % 8)) != 0)
}

pub fn first_differing_bit(left: &[u8; TREE_KEY_BYTES], right: &[u8; TREE_KEY_BYTES]) -> Option<u16> {
    left.iter().zip(right).enumerate().find_map(|(byte, (a, b))| {
        let different = a ^ b;
        (different != 0).then(|| byte as u16 * 8 + different.leading_zeros() as u16)
    })
}

/// Exact existing full-UTXO record order, independent of bincode and the shortened on-disk key.
pub fn write_record(writer: &mut impl HasherBase, outpoint: &TransactionOutpoint, entry: &UtxoEntry) {
    crate::muhash::write_utxo(writer, entry, outpoint);
}

#[derive(thiserror::Error, Debug)]
pub enum TreeError<E> {
    #[error("T32 backing read failed: {0}")]
    Read(E),
    #[error("T32 node {0} has inconsistent content or shape")]
    InvalidNode(Hash),
    #[error("T32 branch path is not canonical")]
    InvalidPath,
    #[error("T32 root has inconsistent count or empty encoding")]
    InvalidRoot,
    #[error("T32 record count overflow or underflow")]
    CountOverflow,
    #[error("T32 outpoint {0:?} already exists")]
    DuplicateOutpoint(TransactionOutpoint),
    #[error("T32 outpoint {0:?} is missing")]
    MissingOutpoint(TransactionOutpoint),
    #[error("T32 removed record {0:?} differs from the stored record")]
    RecordMismatch(TransactionOutpoint),
    #[error("T32 rebuild input is not strictly ordered by the full canonical key")]
    UnorderedInput,
}

/// A bounded transition overlay, containing only new nodes reachable from its final root.
#[derive(Clone, Debug)]
pub struct PreparedTreeUpdate {
    pub root: TreeRoot,
    pub nodes: HashMap<Hash, TreeNode>,
}

impl PreparedTreeUpdate {
    pub fn unchanged(root: TreeRoot) -> Self {
        Self { root, nodes: HashMap::new() }
    }
}

#[derive(Clone, Copy)]
struct BranchStep {
    split_bit: u16,
    left: Hash,
    right: Hash,
    took_right: bool,
}

impl BranchStep {
    fn selected(self) -> Hash {
        if self.took_right { self.right } else { self.left }
    }

    fn sibling(self) -> Hash {
        if self.took_right { self.left } else { self.right }
    }

    fn with_child(self, child: Hash) -> TreeNode {
        TreeNode::Branch {
            split_bit: self.split_bit,
            left: if self.took_right { self.left } else { child },
            right: if self.took_right { child } else { self.right },
        }
    }
}

struct TreeEditor<F> {
    read: F,
    nodes: HashMap<Hash, TreeNode>,
}

impl<F, E> TreeEditor<F>
where
    F: FnMut(Hash) -> Result<TreeNode, E>,
{
    fn load(&mut self, hash: Hash) -> Result<TreeNode, TreeError<E>> {
        let node = match self.nodes.get(&hash) {
            Some(node) => node.clone(),
            None => (self.read)(hash).map_err(TreeError::Read)?,
        };
        if !node.has_valid_shape() || node.hash() != hash {
            return Err(TreeError::InvalidNode(hash));
        }
        Ok(node)
    }

    fn stage(&mut self, node: TreeNode) -> Hash {
        let hash = node.hash();
        self.nodes.insert(hash, node);
        hash
    }

    fn path(&mut self, mut node: Hash, key: &[u8; TREE_KEY_BYTES]) -> Result<(Vec<BranchStep>, TreeNode), TreeError<E>> {
        let mut path: Vec<BranchStep> = Vec::new();
        loop {
            match self.load(node)? {
                leaf @ TreeNode::Leaf { .. } => {
                    let TreeNode::Leaf { outpoint, .. } = &leaf else { unreachable!() };
                    let found_key = outpoint_key(outpoint);
                    if path.iter().any(|step| key_bit(&found_key, step.split_bit) != Some(step.took_right)) {
                        return Err(TreeError::InvalidPath);
                    }
                    return Ok((path, leaf));
                }
                TreeNode::Branch { split_bit, left, right } => {
                    if path.last().is_some_and(|previous| previous.split_bit >= split_bit) {
                        return Err(TreeError::InvalidPath);
                    }
                    let took_right = key_bit(key, split_bit).ok_or(TreeError::InvalidPath)?;
                    let step = BranchStep { split_bit, left, right, took_right };
                    node = step.selected();
                    path.push(step);
                }
            }
        }
    }

    fn rebuild_path(&mut self, path: &[BranchStep], mut child: Hash) -> Hash {
        for step in path.iter().rev() {
            child = self.stage(step.with_child(child));
        }
        child
    }

    fn insert(&mut self, root: &mut TreeRoot, outpoint: TransactionOutpoint, entry: UtxoEntry) -> Result<(), TreeError<E>> {
        let records = root.records.checked_add(1).ok_or(TreeError::CountOverflow)?;
        let leaf = TreeNode::Leaf { outpoint, entry };
        if root.records == 0 {
            *root = TreeRoot { node: self.stage(leaf), records };
            return Ok(());
        }

        let key = outpoint_key(&outpoint);
        let (path, found) = self.path(root.node, &key)?;
        let TreeNode::Leaf { outpoint: found_outpoint, .. } = found else { unreachable!() };
        let split_bit = first_differing_bit(&key, &outpoint_key(&found_outpoint)).ok_or(TreeError::DuplicateOutpoint(outpoint))?;
        let cut = path.partition_point(|step| step.split_bit < split_bit);
        if path.get(cut).is_some_and(|step| step.split_bit == split_bit) {
            return Err(TreeError::InvalidPath);
        }
        let existing = if cut == 0 { root.node } else { path[cut - 1].selected() };
        let new_leaf = self.stage(leaf);
        let took_right = key_bit(&key, split_bit).ok_or(TreeError::InvalidPath)?;
        let branch = self.stage(TreeNode::Branch {
            split_bit,
            left: if took_right { existing } else { new_leaf },
            right: if took_right { new_leaf } else { existing },
        });
        *root = TreeRoot { node: self.rebuild_path(&path[..cut], branch), records };
        Ok(())
    }

    fn remove(&mut self, root: &mut TreeRoot, outpoint: TransactionOutpoint, expected: &UtxoEntry) -> Result<(), TreeError<E>> {
        if root.records == 0 {
            return Err(TreeError::MissingOutpoint(outpoint));
        }
        let (mut path, found) = self.path(root.node, &outpoint_key(&outpoint))?;
        let TreeNode::Leaf { outpoint: found_outpoint, entry } = found else { unreachable!() };
        if found_outpoint != outpoint {
            return Err(TreeError::MissingOutpoint(outpoint));
        }
        if entry != *expected {
            return Err(TreeError::RecordMismatch(outpoint));
        }
        let records = root.records.checked_sub(1).ok_or(TreeError::CountOverflow)?;
        let node = match path.pop() {
            Some(parent) => self.rebuild_path(&path, parent.sibling()),
            None => empty_node_hash(),
        };
        *root = TreeRoot { node, records };
        if !root.has_valid_empty_encoding() {
            return Err(TreeError::InvalidRoot);
        }
        Ok(())
    }

    fn finish(mut self, root: TreeRoot) -> PreparedTreeUpdate {
        let mut nodes = HashMap::new();
        let mut pending = vec![root.node];
        while let Some(hash) = pending.pop() {
            if let Some(node) = self.nodes.remove(&hash) {
                if let Some(children) = node.children() {
                    pending.extend(children);
                }
                nodes.insert(hash, node);
            }
        }
        PreparedTreeUpdate { root, nodes }
    }
}

/// Apply an already accepted UTXO diff. A same-key remove/add is a metadata replacement.
/// The read callback only needs the committed tree; speculative nodes stay in this call.
pub fn prepare_update<E>(
    mut root: TreeRoot,
    diff: &impl ImmutableUtxoDiff,
    read: impl FnMut(Hash) -> Result<TreeNode, E>,
) -> Result<PreparedTreeUpdate, TreeError<E>> {
    if !root.has_valid_empty_encoding() {
        return Err(TreeError::InvalidRoot);
    }
    let mut editor = TreeEditor { read, nodes: HashMap::new() };
    let mut removed: Vec<_> = diff.removed().iter().collect();
    removed.sort_unstable_by_key(|(outpoint, _)| outpoint_key(outpoint));
    for (outpoint, entry) in removed {
        editor.remove(&mut root, *outpoint, entry)?;
    }
    let mut added: Vec<_> = diff.added().iter().collect();
    added.sort_unstable_by_key(|(outpoint, _)| outpoint_key(outpoint));
    for (outpoint, entry) in added {
        editor.insert(&mut root, *outpoint, entry.clone())?;
    }
    Ok(editor.finish(root))
}

/// Independently rebuild a root from an ordered persisted UTXO stream. The frontier has
/// at most 288 entries regardless of live-set size; no persistent node writes occur here.
pub fn root_from_sorted_entries<E>(
    entries: impl Iterator<Item = Result<(TransactionOutpoint, UtxoEntry), E>>,
) -> Result<TreeRoot, TreeError<E>> {
    let mut root = TreeRoot::empty();
    let mut previous: Option<[u8; TREE_KEY_BYTES]> = None;
    let mut frontier: Vec<(u16, Hash)> = Vec::new();
    for item in entries {
        let (outpoint, entry) = item.map_err(TreeError::Read)?;
        let key = outpoint_key(&outpoint);
        let next = TreeNode::Leaf { outpoint, entry }.hash();
        if let Some(previous) = previous {
            if previous >= key {
                return Err(TreeError::UnorderedInput);
            }
            let split_bit = first_differing_bit(&previous, &key).ok_or(TreeError::UnorderedInput)?;
            while frontier.last().is_some_and(|(bit, _)| *bit > split_bit) {
                let (bit, left) = frontier.pop().unwrap();
                root.node = TreeNode::Branch { split_bit: bit, left, right: root.node }.hash();
            }
            if frontier.last().is_some_and(|(bit, _)| *bit == split_bit) {
                return Err(TreeError::InvalidPath);
            }
            frontier.push((split_bit, root.node));
        }
        root.node = next;
        root.records = root.records.checked_add(1).ok_or(TreeError::CountOverflow)?;
        previous = Some(key);
    }
    while let Some((split_bit, left)) = frontier.pop() {
        root.node = TreeNode::Branch { split_bit, left, right: root.node }.hash();
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        tx::{ScriptPublicKey, scriptvec},
        utxo::utxo_diff::UtxoDiff,
    };
    use std::convert::Infallible;

    fn fixture(index: u32) -> TreeNode {
        TreeNode::Leaf {
            outpoint: TransactionOutpoint::new(Hash::from_bytes(std::array::from_fn(|i| i as u8)), index),
            entry: UtxoEntry::new(100_000_000, ScriptPublicKey::new(1, scriptvec![0, 1, 255]), 0x0102_0304_0506_0708, true),
        }
    }

    #[test]
    fn independent_encoding_and_root_vectors() {
        // Independently calculated by testing/fixtures/t32_state_reference.py.
        assert_eq!(empty_node_hash().to_string(), "b0f27bc7ed1ed054c625b40034938c78d65893d2378fd0bcf3f515e41d7522a2");
        assert_eq!(TreeRoot::empty().commitment().to_string(), "e2f495078f34460597aaa318690429de9c2dd52bc7ed219b503529f991e44bc8");
        let first = fixture(0);
        assert_eq!(first.hash().to_string(), "e51855e3fe4503753eb49e1bfa1ae7f494fb93332f49d7e893a6a48a6ac81346");
        assert_eq!(
            TreeRoot { node: first.hash(), records: 1 }.commitment().to_string(),
            "c1b18a91472a0c7282fb21fa923bf35369798f7b3a2e30b37f00d7a570033be0"
        );

        let second = fixture(256);
        let pair = TreeNode::Branch { split_bit: 271, left: first.hash(), right: second.hash() };
        assert_eq!(pair.hash().to_string(), "61d306366352f9f39ce5ea20e28590ad2fa874fc0c463718d36512cafb12f3fe");
        assert_eq!(
            TreeRoot { node: pair.hash(), records: 2 }.commitment().to_string(),
            "940493277273b0f3383c4bd9ad71d87c5638e78612a1c500a99aaa74a761c545"
        );

        struct RecordBytes(Vec<u8>);
        impl HasherBase for RecordBytes {
            fn update<A: AsRef<[u8]>>(&mut self, data: A) -> &mut Self {
                self.0.extend_from_slice(data.as_ref());
                self
            }
        }
        let TreeNode::Leaf { outpoint, entry } = first else { unreachable!() };
        let mut bytes = RecordBytes(Vec::new());
        write_record(&mut bytes, &outpoint, &entry);
        let mut hex = vec![0; bytes.0.len() * 2];
        faster_hex::hex_encode(&bytes.0, &mut hex).unwrap();
        assert_eq!(
            std::str::from_utf8(&hex).unwrap(),
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f00000000080706050403020100e1f5050000000001010003000000000000000001ff"
        );
    }

    #[test]
    fn full_key_bit_order_covers_the_little_endian_index_boundaries() {
        let txid = Hash::from_bytes([0; 32]);
        for index in [0, 1, 255, 256, 65535, 65536, u32::MAX] {
            let key = outpoint_key(&TransactionOutpoint::new(txid, index));
            assert_eq!(key.len(), 36);
            assert_eq!(&key[32..], &index.to_le_bytes());
            for bit in 0..TREE_KEY_BITS {
                let expected = key[usize::from(bit / 8)] & (1 << (7 - bit % 8)) != 0;
                assert_eq!(key_bit(&key, bit), Some(expected));
            }
            assert_eq!(key_bit(&key, TREE_KEY_BITS), None);
            assert_eq!(first_differing_bit(&key, &key), None);
        }
        let first = outpoint_key(&TransactionOutpoint::new(txid, 0));
        let second = outpoint_key(&TransactionOutpoint::new(txid, 256));
        assert_eq!(first_differing_bit(&first, &second), Some(271));
    }

    #[test]
    fn changed_acceptance_metadata_and_malformed_shapes_are_distinct() {
        let first = fixture(0);
        let second = fixture(256);
        let mut changed = first.clone();
        if let TreeNode::Leaf { entry, .. } = &mut changed {
            entry.block_daa_score += 1;
        }
        let changed_pair = TreeNode::Branch { split_bit: 271, left: changed.hash(), right: second.hash() };
        assert_eq!(
            TreeRoot { node: changed_pair.hash(), records: 2 }.commitment().to_string(),
            "e7fa71dfa4c8663a54dcdadacb36f3803ce1784714fd43a07e806efecfe84ecb"
        );
        assert!(!TreeNode::Branch { split_bit: TREE_KEY_BITS, left: first.hash(), right: second.hash() }.has_valid_shape());
        assert!(!TreeNode::Branch { split_bit: 0, left: empty_node_hash(), right: second.hash() }.has_valid_shape());
        assert!(!TreeNode::Branch { split_bit: 0, left: first.hash(), right: first.hash() }.has_valid_shape());
        assert!(!TreeRoot { node: first.hash(), records: 0 }.has_valid_empty_encoding());
        assert!(!TreeRoot { node: empty_node_hash(), records: 1 }.has_valid_empty_encoding());
        assert!(TreeRoot::empty().has_valid_empty_encoding());
    }

    fn records() -> Vec<(TransactionOutpoint, UtxoEntry)> {
        [0, 1, 255, 256, 65535, 65536, u32::MAX]
            .into_iter()
            .flat_map(|index| {
                (0..8).map(move |leading_bit| {
                    let mut txid = [0; 32];
                    txid[0] = 1 << leading_bit;
                    (
                        TransactionOutpoint::new(Hash::from_bytes(txid), index),
                        UtxoEntry::new(u64::from(index) + 1, ScriptPublicKey::new(0, scriptvec![81]), 23, false),
                    )
                })
            })
            .collect()
    }

    // Separate bulk construction partitions the complete small fixture by its extreme
    // keys; it does not use the incremental editor or the streaming frontier algorithm.
    fn reference_root(records: &[(TransactionOutpoint, UtxoEntry)]) -> TreeRoot {
        fn subtree(records: &[(TransactionOutpoint, UtxoEntry)]) -> Hash {
            if records.len() == 1 {
                return TreeNode::Leaf { outpoint: records[0].0, entry: records[0].1.clone() }.hash();
            }
            let first = outpoint_key(&records[0].0);
            let last = outpoint_key(&records.last().unwrap().0);
            let split_bit = (0..TREE_KEY_BITS).find(|&bit| key_bit(&first, bit) != key_bit(&last, bit)).unwrap();
            let split = records.partition_point(|(outpoint, _)| key_bit(&outpoint_key(outpoint), split_bit) == Some(false));
            TreeNode::Branch { split_bit, left: subtree(&records[..split]), right: subtree(&records[split..]) }.hash()
        }
        if records.is_empty() {
            return TreeRoot::empty();
        }
        let mut records = records.to_vec();
        records.sort_unstable_by_key(|(outpoint, _)| outpoint_key(outpoint));
        TreeRoot { node: subtree(&records), records: records.len() as u64 }
    }

    fn apply(root: TreeRoot, diff: &impl ImmutableUtxoDiff, stored: &mut HashMap<Hash, TreeNode>) -> PreparedTreeUpdate {
        let update = prepare_update(root, diff, |hash| stored.get(&hash).cloned().ok_or(hash)).unwrap();
        stored.extend(update.nodes.clone());
        update
    }

    #[test]
    fn incremental_permutations_removal_and_metadata_replacement_match_bulk_and_streaming_roots() {
        let records = records();
        let expected = reference_root(&records);
        for reverse in [false, true] {
            let mut ordered = records.clone();
            if reverse {
                ordered.reverse();
            }
            let mut stored = HashMap::new();
            let mut root = TreeRoot::empty();
            let mut current = Vec::new();
            for record in ordered {
                current.push(record.clone());
                let diff = UtxoDiff::new([record].into_iter().collect(), HashMap::new());
                let update = apply(root, &diff, &mut stored);
                root = update.root;
                assert_eq!(root, reference_root(&current));
                assert!(update.nodes.len() <= usize::from(TREE_KEY_BITS) + 1);
            }
            assert_eq!(root, expected);

            let (outpoint, old_entry) = records[17].clone();
            let mut new_entry = old_entry.clone();
            new_entry.block_daa_score += 1;
            let replacement =
                UtxoDiff::new([(outpoint, new_entry.clone())].into_iter().collect(), [(outpoint, old_entry)].into_iter().collect());
            let changed = apply(root, &replacement, &mut stored).root;
            assert_ne!(changed, root);
            let mut changed_records = records.clone();
            changed_records[17].1 = new_entry;
            assert_eq!(changed, reference_root(&changed_records));
            root = apply(changed, &replacement.as_reversed(), &mut stored).root;
            assert_eq!(root, expected);

            for record in &records {
                let diff = UtxoDiff::new(HashMap::new(), [record.clone()].into_iter().collect());
                root = apply(root, &diff, &mut stored).root;
                current.retain(|(outpoint, _)| *outpoint != record.0);
                assert_eq!(root, reference_root(&current));
            }
            assert_eq!(root, TreeRoot::empty());
        }

        let mut sorted = records;
        sorted.sort_unstable_by_key(|(outpoint, _)| outpoint_key(outpoint));
        assert_eq!(root_from_sorted_entries(sorted.clone().into_iter().map(Ok::<_, Infallible>)).unwrap(), expected);
        assert!(matches!(root_from_sorted_entries(sorted.into_iter().rev().map(Ok::<_, Infallible>)), Err(TreeError::UnorderedInput)));
    }

    #[test]
    fn transition_overlay_excludes_transient_nodes_and_invalid_changes_do_not_escape() {
        let records = records();
        let diff = UtxoDiff::new(records.clone().into_iter().collect(), HashMap::new());
        let update = prepare_update(TreeRoot::empty(), &diff, |hash| Err::<TreeNode, _>(hash)).unwrap();
        assert_eq!(update.root, reference_root(&records));
        assert_eq!(update.nodes.len(), 2 * records.len() - 1);
        let reader = |hash| update.nodes.get(&hash).cloned().ok_or(hash);
        let duplicate = UtxoDiff::new([records[0].clone()].into_iter().collect(), HashMap::new());
        assert!(matches!(prepare_update(update.root, &duplicate, reader), Err(TreeError::DuplicateOutpoint(_))));
        let mut wrong = records[0].clone();
        wrong.1.block_daa_score += 1;
        let removal = UtxoDiff::new(HashMap::new(), [wrong].into_iter().collect());
        assert!(matches!(prepare_update(update.root, &removal, reader), Err(TreeError::RecordMismatch(_))));
        let removal = UtxoDiff::new(HashMap::new(), [records[0].clone()].into_iter().collect());
        assert!(matches!(prepare_update(update.root, &removal, |hash| Err::<TreeNode, _>(hash)), Err(TreeError::Read(_))));
        assert!(matches!(prepare_update(update.root, &removal, |_| Ok::<_, Infallible>(fixture(0))), Err(TreeError::InvalidNode(_))));
        let empty = root_from_sorted_entries(std::iter::empty::<Result<(TransactionOutpoint, UtxoEntry), Infallible>>()).unwrap();
        assert_eq!(empty, TreeRoot::empty());
    }
}
