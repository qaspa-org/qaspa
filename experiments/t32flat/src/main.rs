//! Prototype: T32 root over a flat RocksDB UTXO store + in-memory "big node" skeleton.
//! Big node = Patricia node whose subtree has > S leaves. Small subtrees are recomputed
//! from the flat key range on demand. Root must equal `root_from_sorted_entries`.

use kaspa_consensus_core::{
    tx::{ScriptPublicKey, ScriptVec, TransactionOutpoint, UtxoEntry},
    utxo::state_commitment::{TreeRoot, empty_node_hash, root_from_sorted_entries},
};
use kaspa_database::prelude::RocksDbPreset;
pub type DB = rocksdb::DBWithThreadMode<rocksdb::MultiThreaded>;
mod e1;
use kaspa_hashes::{Hash, HasherBase, QaspaUtxoBranchT32Hash, QaspaUtxoLeafT32Hash};
use rand::{Rng, RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rocksdb::{ReadOptions, WriteBatch, WriteOptions};
use std::{
    cell::Cell,
    collections::BTreeMap,
    convert::Infallible,
    hint::black_box,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};

type Key = [u8; 36];
const KBITS: u16 = 288;

thread_local! {
    static LH: Cell<u64> = const { Cell::new(0) };
    static BH: Cell<u64> = const { Cell::new(0) };
    static SEEKS: Cell<u64> = const { Cell::new(0) };
    static READS: Cell<u64> = const { Cell::new(0) };
    static RNS: Cell<u64> = const { Cell::new(0) };
    static SNS: Cell<u64> = const { Cell::new(0) };
}
fn add(c: &'static std::thread::LocalKey<Cell<u64>>, n: u64) {
    c.with(|x| x.set(x.get() + n));
}
fn get(c: &'static std::thread::LocalKey<Cell<u64>>) -> u64 {
    c.with(|x| x.get())
}
#[derive(Clone, Copy, Default)]
struct Ctr {
    lh: u64,
    bh: u64,
    seeks: u64,
    reads: u64,
    rns: u64,
    sns: u64,
}
fn ctr() -> Ctr {
    Ctr { lh: get(&LH), bh: get(&BH), seeks: get(&SEEKS), reads: get(&READS), rns: get(&RNS), sns: get(&SNS) }
}

#[inline]
fn bit(k: &Key, b: u16) -> bool {
    k[(b / 8) as usize] & (0x80 >> (b % 8)) != 0
}
#[inline]
fn setbit(k: &mut Key, b: u16, v: bool) {
    let m = 0x80u8 >> (b % 8);
    if v { k[(b / 8) as usize] |= m } else { k[(b / 8) as usize] &= !m }
}
#[inline]
fn fdb(a: &Key, b: &Key) -> u16 {
    for i in 0..36 {
        let x = a[i] ^ b[i];
        if x != 0 {
            return i as u16 * 8 + x.leading_zeros() as u16;
        }
    }
    KBITS
}

fn leaf_hash(key: &Key, tail: &[u8]) -> Hash {
    add(&LH, 1);
    let mut h = QaspaUtxoLeafT32Hash::new();
    h.update(key).update(tail);
    h.finalize()
}
fn branch_hash(b: u16, l: Hash, r: Hash) -> Hash {
    add(&BH, 1);
    let mut h = QaspaUtxoBranchT32Hash::new();
    h.update(b.to_le_bytes()).update(l).update(r);
    h.finalize()
}

// ---------- record encoding (exact write_utxo order after the outpoint) ----------
fn entry_for(key: &Key, salt: u64) -> UtxoEntry {
    let mut s = u64::from_le_bytes(key[..8].try_into().unwrap()) ^ u64::from(u32::from_le_bytes(key[32..].try_into().unwrap())) ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut next = || {
        s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = s;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let mut spk = [0u8; 32];
    for c in spk.chunks_mut(8) {
        c.copy_from_slice(&next().to_le_bytes());
    }
    UtxoEntry::new(next() % 1_000_000_000_000 + 1, ScriptPublicKey::new(0, ScriptVec::from_slice(&spk)), next() % 1_000_000_000, salt % 7 == 3)
}
fn tail_of(e: &UtxoEntry) -> Vec<u8> {
    let s = e.script_public_key.script();
    let mut v = Vec::with_capacity(27 + s.len());
    v.extend_from_slice(&e.block_daa_score.to_le_bytes());
    v.extend_from_slice(&e.amount.to_le_bytes());
    v.push(e.is_coinbase as u8);
    v.extend_from_slice(&e.script_public_key.version().to_le_bytes());
    v.extend_from_slice(&(s.len() as u64).to_le_bytes());
    v.extend_from_slice(s);
    v
}
fn entry_from_tail(t: &[u8]) -> UtxoEntry {
    let daa = u64::from_le_bytes(t[0..8].try_into().unwrap());
    let amount = u64::from_le_bytes(t[8..16].try_into().unwrap());
    let cb = t[16] != 0;
    let ver = u16::from_le_bytes(t[17..19].try_into().unwrap());
    let len = u64::from_le_bytes(t[19..27].try_into().unwrap()) as usize;
    UtxoEntry::new(amount, ScriptPublicKey::new(ver, ScriptVec::from_slice(&t[27..27 + len])), daa, cb)
}
fn outpoint_of(k: &Key) -> TransactionOutpoint {
    TransactionOutpoint::new(Hash::from_bytes(k[..32].try_into().unwrap()), u32::from_le_bytes(k[32..].try_into().unwrap()))
}
/// DB value = leaf hash (32, optional cache) ++ tail.
fn value_for(key: &Key, salt: u64) -> Vec<u8> {
    let tail = tail_of(&entry_for(key, salt));
    let mut v = leaf_hash(key, &tail).as_bytes().to_vec();
    v.extend_from_slice(&tail);
    v
}

// ---------- in-memory skeleton ----------
#[derive(Clone, Copy, Debug)]
enum Child {
    Empty,
    Small(Hash, u32),
    Big(u32),
}
#[allow(dead_code)]
struct Node {
    prefix: Key, // any key of the subtree; bits [0, split) are the common prefix
    split: u16,
    count: u64,
    hash: Hash,
    kids: [Child; 2],
}
struct Arena {
    nodes: Vec<Node>,
    free: Vec<u32>,
    s: u64,
}
impl Arena {
    fn new(s: u64) -> Self {
        Self { nodes: Vec::new(), free: Vec::new(), s }
    }
    fn hash(&self, c: Child) -> Hash {
        match c {
            Child::Empty => empty_node_hash(),
            Child::Small(h, _) => h,
            Child::Big(i) => self.nodes[i as usize].hash,
        }
    }
    fn count(&self, c: Child) -> u64 {
        match c {
            Child::Empty => 0,
            Child::Small(_, n) => n as u64,
            Child::Big(i) => self.nodes[i as usize].count,
        }
    }
    fn alloc(&mut self, n: Node) -> u32 {
        if let Some(i) = self.free.pop() {
            self.nodes[i as usize] = n;
            i
        } else {
            self.nodes.push(n);
            (self.nodes.len() - 1) as u32
        }
    }
    fn release(&mut self, c: Child) {
        if let Child::Big(i) = c {
            let kids = self.nodes[i as usize].kids;
            self.free.push(i);
            self.release(kids[0]);
            self.release(kids[1]);
        }
    }
    fn merge(&mut self, b: u16, l: Child, r: Child, lkey: Key) -> Child {
        let count = self.count(l) + self.count(r);
        let hash = branch_hash(b, self.hash(l), self.hash(r));
        if count > self.s {
            Child::Big(self.alloc(Node { prefix: lkey, split: b, count, hash, kids: [l, r] }))
        } else {
            Child::Small(hash, count as u32)
        }
    }
    fn live(&self) -> usize {
        self.nodes.len() - self.free.len()
    }
}

/// Streaming frontier builder over ordered items (leaves or prefix-aligned subtrees).
struct Builder {
    frontier: Vec<(u16, Child, Key)>,
    cur: Option<(Child, Key, Key)>,
}
impl Builder {
    fn new() -> Self {
        Self { frontier: Vec::with_capacity(64), cur: None }
    }
    fn push(&mut self, a: &mut Arena, c: Child, first: Key, last: Key) {
        if let Some((mut cc, mut cf, cl)) = self.cur.take() {
            let split = fdb(&cl, &first);
            assert!(split < KBITS, "unordered");
            while let Some(&(b, l, lf)) = self.frontier.last() {
                if b > split {
                    self.frontier.pop();
                    cc = a.merge(b, l, cc, lf);
                    cf = lf;
                } else {
                    break;
                }
            }
            self.frontier.push((split, cc, cf));
        }
        self.cur = Some((c, first, last));
    }
    fn finish(mut self, a: &mut Arena) -> Option<(Child, Key, Key)> {
        let (mut c, mut f, l) = self.cur.take()?;
        while let Some((b, lc, lf)) = self.frontier.pop() {
            c = a.merge(b, lc, c, lf);
            f = lf;
        }
        Some((c, f, l))
    }
}

type Overlay = BTreeMap<Key, Option<Vec<u8>>>;

struct Store {
    db: Arc<DB>,
    cache: bool,
    off: usize,
}
fn bounds(pk: &Key, d: u16) -> (Key, Option<Key>) {
    let (mut lo, mut hi) = (*pk, *pk);
    if d < KBITS {
        let byte = (d / 8) as usize;
        let keep = !(0xFFu8 >> (d % 8));
        lo[byte] &= keep;
        hi[byte] |= !keep;
        for i in byte + 1..36 {
            lo[i] = 0;
            hi[i] = 0xFF;
        }
    }
    let mut he = hi;
    for i in (0..36).rev() {
        if he[i] == 0xFF {
            he[i] = 0;
        } else {
            he[i] += 1;
            return (lo, Some(he));
        }
    }
    (lo, None)
}
impl Store {
    fn lh(&self, k: &Key, v: &[u8]) -> Hash {
        if self.cache { Hash::from_bytes(v[..32].try_into().unwrap()) } else { leaf_hash(k, &v[self.off..]) }
    }
}
type RawIt<'a> = rocksdb::DBRawIteratorWithThreadMode<'a, rocksdb::DBWithThreadMode<rocksdb::MultiThreaded>>;
/// One RocksDB iterator per block (snapshot of the committed flat store); regions are seek + next.
type Prefetch = std::collections::HashMap<(Key, u16), Vec<(Key, Hash)>>;
struct Reader<'a> {
    st: &'a Store,
    it: RawIt<'a>,
    pre: Option<&'a Prefetch>,
}
impl<'a> Reader<'a> {
    fn new(st: &'a Store) -> Self {
        Self { st, it: st.db.raw_iterator(), pre: None }
    }
    fn read_region(&mut self, pk: &Key, d: u16, ov: &Overlay, out: &mut Vec<(Key, Hash)>) {
        out.clear();
        let t0 = Instant::now();
        let (lo, hi) = bounds(pk, d);
        if let Some(v) = self.pre.and_then(|p| p.get(&(lo, d))) {
            let mut ovi = match hi {
                Some(h) => ov.range(lo..h),
                None => ov.range(lo..),
            }
            .peekable();
            for &(k, h) in v {
                while let Some((ok, ovv)) = ovi.peek() {
                    if **ok < k {
                        if let Some(v) = ovv {
                            out.push((**ok, self.st.lh(ok, v)));
                        }
                        ovi.next();
                    } else {
                        break;
                    }
                }
                match ovi.peek() {
                    Some((ok, ovv)) if **ok == k => {
                        if let Some(v) = ovv {
                            out.push((k, self.st.lh(&k, v)));
                        }
                        ovi.next();
                    }
                    _ => out.push((k, h)),
                }
            }
            for (ok, ovv) in ovi {
                if let Some(v) = ovv {
                    out.push((*ok, self.st.lh(ok, v)));
                }
            }
            add(&RNS, t0.elapsed().as_nanos() as u64);
            return;
        }
        let it = &mut self.it;
        it.seek(lo);
        add(&SNS, t0.elapsed().as_nanos() as u64);
        add(&SEEKS, 1);
        let mut ovi = match hi {
            Some(h) => ov.range(lo..h),
            None => ov.range(lo..),
        }
        .peekable();
        let mut n = 0;
        while it.valid() {
            let k: Key = it.key().unwrap().try_into().unwrap();
            if hi.is_some_and(|h| k >= h) {
                break;
            }
            n += 1;
            while let Some((ok, ovv)) = ovi.peek() {
                if **ok < k {
                    if let Some(v) = ovv {
                        out.push((**ok, self.st.lh(ok, v)));
                    }
                    ovi.next();
                } else {
                    break;
                }
            }
            match ovi.peek() {
                Some((ok, ovv)) if **ok == k => {
                    if let Some(v) = ovv {
                        out.push((k, self.st.lh(&k, v)));
                    }
                    ovi.next();
                }
                _ => out.push((k, self.st.lh(&k, it.value().unwrap()))),
            }
            it.next();
        }
        for (ok, ovv) in ovi {
            if let Some(v) = ovv {
                out.push((*ok, self.st.lh(ok, v)));
            }
        }
        add(&READS, n);
        add(&RNS, t0.elapsed().as_nanos() as u64);
    }
}

fn build_region(a: &mut Arena, st: &mut Reader, ov: &Overlay, pk: &Key, d: u16, buf: &mut Vec<(Key, Hash)>) -> Child {
    st.read_region(pk, d, ov, buf);
    let mut b = Builder::new();
    for (k, h) in buf.iter() {
        b.push(a, Child::Small(*h, 1), *k, *k);
    }
    b.finish(a).map(|x| x.0).unwrap_or(Child::Empty)
}

/// Apply sorted changes (key, delta in {-1,0,+1}) below child `c` occupying region (pk, d).
fn upd(a: &mut Arena, st: &mut Reader, ov: &Overlay, c: Child, pk: &Key, d: u16, ch: &[(Key, i8)], buf: &mut Vec<(Key, Hash)>) -> Child {
    if ch.is_empty() {
        return c;
    }
    let delta: i64 = ch.iter().map(|x| x.1 as i64).sum();
    let newc = a.count(c) as i64 + delta;
    assert!(newc >= 0);
    if newc == 0 {
        a.release(c);
        return Child::Empty;
    }
    let i = match c {
        Child::Big(i) if newc as u64 > a.s => i,
        _ => {
            a.release(c);
            return build_region(a, st, ov, pk, d, buf);
        }
    };
    let (np, t) = (a.nodes[i as usize].prefix, a.nodes[i as usize].split);
    let q = fdb(&ch[0].0, &np).min(fdb(&ch[ch.len() - 1].0, &np));
    if q < t {
        // Insertions diverge above this node: new branch at q.
        let side = bit(&np, q);
        let pp = ch.partition_point(|(k, _)| !bit(k, q));
        let (zero, one) = ch.split_at(pp);
        let (same, other) = if side { (one, zero) } else { (zero, one) };
        let ac = upd(a, st, ov, Child::Big(i), &np, q + 1, same, buf);
        let mut opk = np;
        setbit(&mut opk, q, !side);
        let bc = upd(a, st, ov, Child::Empty, &opk, q + 1, other, buf);
        let (l, r) = if side { (bc, ac) } else { (ac, bc) };
        return match (l, r) {
            (Child::Empty, x) | (x, Child::Empty) => x,
            _ => a.merge(q, l, r, np),
        };
    }
    let pp = ch.partition_point(|(k, _)| !bit(k, t));
    let kids = a.nodes[i as usize].kids;
    let (mut lpk, mut rpk) = (np, np);
    setbit(&mut lpk, t, false);
    setbit(&mut rpk, t, true);
    let l = upd(a, st, ov, kids[0], &lpk, t + 1, &ch[..pp], buf);
    let r = upd(a, st, ov, kids[1], &rpk, t + 1, &ch[pp..], buf);
    match (l, r) {
        (Child::Empty, x) | (x, Child::Empty) => {
            a.free.push(i);
            x
        }
        _ => {
            let hash = branch_hash(t, a.hash(l), a.hash(r));
            let count = a.count(l) + a.count(r);
            let n = &mut a.nodes[i as usize];
            n.kids = [l, r];
            n.hash = hash;
            n.count = count;
            Child::Big(i)
        }
    }
}

struct Tree {
    a: Arena,
    root: Child,
}
impl Tree {
    fn tree_root(&self) -> TreeRoot {
        TreeRoot { node: self.a.hash(self.root), records: self.a.count(self.root) }
    }
}

/// Big nodes with exactly one big child or none-big but reachable (count unary = one Big kid + one Small kid).
fn unary(t: &Tree) -> usize {
    let mut st = vec![t.root];
    let mut u = 0;
    while let Some(c) = st.pop() {
        if let Child::Big(i) = c {
            let k = t.a.nodes[i as usize].kids;
            let nb = k.iter().filter(|c| matches!(c, Child::Big(_))).count();
            if nb == 1 {
                u += 1;
            }
            st.extend(k);
        }
    }
    u
}

fn rebuild(st: &Store, s: u64, threads: usize) -> Tree {
    if threads <= 1 {
        let mut a = Arena::new(s);
        let mut b = Builder::new();
        let mut ro = ReadOptions::default();
        ro.fill_cache(false);
        ro.set_readahead_size(4 << 20);
        let mut it = st.db.raw_iterator_opt(ro);
        it.seek_to_first();
        while it.valid() {
            let k: Key = it.key().unwrap().try_into().unwrap();
            let h = st.lh(&k, it.value().unwrap());
            b.push(&mut a, Child::Small(h, 1), k, k);
            it.next();
        }
        let root = b.finish(&mut a).map(|x| x.0).unwrap_or(Child::Empty);
        return Tree { a, root };
    }
    const PARTS: usize = 256;
    let next = AtomicUsize::new(0);
    let per_thread: Vec<(Arena, Vec<(usize, Option<(Child, Key, Key)>)>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..threads)
            .map(|_| {
                sc.spawn(|| {
                    let mut a = Arena::new(s);
                    let mut res = Vec::new();
                    loop {
                        let p = next.fetch_add(1, Ordering::Relaxed);
                        if p >= PARTS {
                            break;
                        }
                        let mut ro = ReadOptions::default();
                        ro.fill_cache(false);
                        ro.set_readahead_size(4 << 20);
                        ro.set_iterate_lower_bound(vec![p as u8]);
                        if p + 1 < PARTS {
                            ro.set_iterate_upper_bound(vec![(p + 1) as u8]);
                        }
                        let mut it = st.db.raw_iterator_opt(ro);
                        it.seek(&[p as u8]);
                        let mut b = Builder::new();
                        while it.valid() {
                            let k: Key = it.key().unwrap().try_into().unwrap();
                            let h = st.lh(&k, it.value().unwrap());
                            b.push(&mut a, Child::Small(h, 1), k, k);
                            it.next();
                        }
                        res.push((p, b.finish(&mut a)));
                    }
                    (a, res)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut a = Arena::new(s);
    let mut parts: Vec<Option<(Child, Key, Key)>> = vec![None; PARTS];
    for (mut ta, res) in per_thread {
        let off = a.nodes.len() as u32;
        let fix = |c: Child| if let Child::Big(i) = c { Child::Big(i + off) } else { c };
        for n in ta.nodes.iter_mut() {
            n.kids = [fix(n.kids[0]), fix(n.kids[1])];
        }
        a.nodes.append(&mut ta.nodes);
        for (p, r) in res {
            parts[p] = r.map(|(c, f, l)| (fix(c), f, l));
        }
    }
    let mut b = Builder::new();
    for (c, f, l) in parts.into_iter().flatten() {
        b.push(&mut a, c, f, l);
    }
    let root = b.finish(&mut a).map(|x| x.0).unwrap_or(Child::Empty);
    Tree { a, root }
}

fn reference_from_db(db: &DB) -> TreeRoot {
    reference_from_db_off(db, 32)
}
fn reference_from_db_off(db: &DB, off: usize) -> TreeRoot {
    let mut it = db.raw_iterator();
    it.seek_to_first();
    let iter = std::iter::from_fn(move || {
        if !it.valid() {
            return None;
        }
        let k: Key = it.key().unwrap().try_into().unwrap();
        let e = entry_from_tail(&it.value().unwrap()[off..]);
        it.next();
        Some(Ok::<_, Infallible>((outpoint_of(&k), e)))
    });
    root_from_sorted_entries(iter).unwrap()
}

/// Node-like options: RocksDbPreset::Default (parallelism 4, 64 MB mem budget), 256 files.
/// Optional deviations via env: DIRECT=1 (use_direct_reads), BCACHE=<bytes> (LRU block cache), BLOOM=1 (10-bit bloom).
fn db_options() -> rocksdb::Options {
    let mut o = rocksdb::Options::default();
    RocksDbPreset::Default.apply_to_options(&mut o, 4, 64 * 1024 * 1024, None);
    o.set_max_open_files(256);
    o.create_if_missing(true);
    let direct = std::env::var("DIRECT").is_ok_and(|v| v == "1");
    let bcache: Option<usize> = std::env::var("BCACHE").ok().map(|v| v.parse().unwrap());
    let bloom = std::env::var("BLOOM").is_ok_and(|v| v == "1");
    if direct {
        o.set_use_direct_reads(true);
    }
    if bcache.is_some() || bloom {
        let mut t = rocksdb::BlockBasedOptions::default();
        if let Some(b) = bcache {
            t.set_block_cache(&rocksdb::Cache::new_lru_cache(b));
        }
        if bloom {
            t.set_bloom_filter(10.0, false);
        }
        o.set_block_based_table_factory(&t);
    }
    o
}
fn open_db(dir: &Path) -> Arc<DB> {
    Arc::new(DB::open(&db_options(), dir).unwrap())
}

fn rand_key(rng: &mut ChaCha8Rng) -> Key {
    let mut k = [0u8; 36];
    rng.fill_bytes(&mut k[..32]);
    k[32..].copy_from_slice(&rng.gen_range(0u32..4).to_le_bytes());
    k
}
/// Random key sharing exactly `p` leading bits with target (bit p flipped).
fn key_with_prefix(rng: &mut ChaCha8Rng, target: &Key, p: u16, exact: bool) -> Key {
    let mut k = rand_key(rng);
    for b in 0..p {
        setbit(&mut k, b, bit(target, b));
    }
    if exact && p < 256 {
        setbit(&mut k, p, !bit(target, p));
    }
    k
}

/// Apply one block: tree (if any) then flat write. Returns (prep, tree, write) seconds.
fn apply_block(st: &Store, tree: Option<&mut Tree>, ins: &[(Key, u64)], del: &[Key], repl: &[(Key, u64)]) -> (f64, f64, f64) {
    let with_tree = tree.is_some();
    // Flat-only baseline: record bytes (incl. cached leaf hash, to keep the DB valid) are prepared untimed.
    let pre: Vec<Vec<u8>> = if with_tree { Vec::new() } else { ins.iter().chain(repl.iter()).map(|(k, s)| value_for(k, *s)).collect() };
    let mut pre = pre.into_iter();
    let t0 = Instant::now();
    let mut ov: Overlay = BTreeMap::new();
    let mut ch: Vec<(Key, i8)> = Vec::with_capacity(ins.len() + del.len() + repl.len());
    let mut mkv = |k: &Key, s: u64| if with_tree { value_for(k, s) } else { pre.next().unwrap() };
    for (k, s) in ins {
        ov.insert(*k, Some(mkv(k, *s)));
        ch.push((*k, 1));
    }
    for k in del {
        ov.insert(*k, None);
        ch.push((*k, -1));
    }
    for (k, s) in repl {
        ov.insert(*k, Some(mkv(k, *s)));
        ch.push((*k, 0));
    }
    ch.sort_unstable_by(|x, y| x.0.cmp(&y.0));
    let t1 = Instant::now();
    if let Some(tree) = tree {
        let mut buf = Vec::with_capacity(128);
        let root = tree.root;
        let mut rd = Reader::new(st);
        tree.root = upd(&mut tree.a, &mut rd, &ov, root, &[0u8; 36], 0, &ch, &mut buf);
    }
    let t2 = Instant::now();
    let mut batch = WriteBatch::default();
    for (k, v) in &ov {
        match v {
            Some(v) => batch.put(k, v),
            None => batch.delete(k),
        }
    }
    st.db.write(batch).unwrap();
    let t3 = Instant::now();
    ((t1 - t0).as_secs_f64(), (t2 - t1).as_secs_f64(), (t3 - t2).as_secs_f64())
}

fn reference_live(live: &BTreeMap<Key, u64>) -> TreeRoot {
    root_from_sorted_entries(live.iter().map(|(k, s)| Ok::<_, Infallible>((outpoint_of(k), entry_for(k, *s))))).unwrap()
}

fn fresh_dir(name: &str) -> PathBuf {
    let d = PathBuf::from(std::env::var("DBROOT").unwrap()).join(name);
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// Small-N differential test: random blocks with hot 24/48-bit prefixes, replacements and bursts.
fn diff_small(s: u64, cache: bool, blocks: usize, n0: usize) {
    let dir = fresh_dir(&format!("diff_s{s}"));
    let st = Store { db: open_db(&dir), cache, off: 32 };
    let mut rng = ChaCha8Rng::seed_from_u64(s * 7 + cache as u64);
    let mut live: BTreeMap<Key, u64> = BTreeMap::new();
    let mut tree = Tree { a: Arena::new(s), root: Child::Empty };
    let targets: Vec<Key> = (0..3).map(|_| rand_key(&mut rng)).collect();
    let gen_key = |rng: &mut ChaCha8Rng| -> Key {
        let tg = targets[rng.gen_range(0..3)];
        match rng.gen_range(0..10) {
            0..=4 => rand_key(rng),
            5 | 6 => key_with_prefix(rng, &tg, 24, false),
            7 | 8 => key_with_prefix(rng, &tg, 48, false),
            _ => {
                let p = rng.gen_range(0..64);
                key_with_prefix(rng, &tg, p, true)
            }
        }
    };
    let mut maxnodes = 0usize;
    let mut maxinfo = String::new();
    let t = Instant::now();
    for blk in 0..blocks {
        let burst = blk % 500 == 250;
        let target_n = if blk == 0 { n0 } else { 0 };
        let (nins, ndel, nrep) = if blk == 0 {
            (target_n, 0, 0)
        } else if burst {
            (300, 0, 0)
        } else if blk % 500 == 400 {
            (0, live.len().saturating_sub(n0).max(rng.gen_range(0..200)), 0)
        } else {
            (rng.gen_range(0..40), rng.gen_range(0..40), rng.gen_range(0..4))
        };
        let mut ins = Vec::new();
        let mut used = std::collections::HashSet::new();
        for _ in 0..nins {
            let k = gen_key(&mut rng);
            if live.contains_key(&k) || !used.insert(k) {
                continue;
            }
            ins.push((k, rng.gen_range(0..1000)));
        }
        let keys: Vec<Key> = live.keys().copied().collect();
        let mut del = Vec::new();
        let mut repl = Vec::new();
        for _ in 0..ndel.min(keys.len()) {
            let k = keys[rng.gen_range(0..keys.len())];
            if used.insert(k) {
                del.push(k);
            }
        }
        for _ in 0..nrep.min(keys.len()) {
            let k = keys[rng.gen_range(0..keys.len())];
            if used.insert(k) {
                repl.push((k, rng.gen_range(1000..2000)));
            }
        }
        apply_block(&st, Some(&mut tree), &ins, &del, &repl);
        for (k, s) in &ins {
            live.insert(*k, *s);
        }
        for k in &del {
            live.remove(k);
        }
        for (k, s) in &repl {
            live.insert(*k, *s);
        }
        let got = tree.tree_root();
        let exp = reference_live(&live);
        assert_eq!(got, exp, "root mismatch at block {blk} S={s}");
        let nodes = tree.a.live();
        assert!(nodes <= live.len(), "node bound");
        if nodes > maxnodes {
            maxnodes = nodes;
            maxinfo = format!("N={} unary={} (2N/S={})", live.len(), unary(&tree), 2 * live.len() as u64 / s);
        }
        if blk % 1000 == 999 {
            let rb = rebuild(&st, s, 4).tree_root();
            assert_eq!(rb, exp, "rebuild mismatch");
        }
    }
    println!(
        "DIFF-SMALL S={s} cache={cache} blocks={blocks} final_N={} max_nodes={maxnodes} at {maxinfo} OK ({:.1}s)",
        live.len(),
        t.elapsed().as_secs_f64()
    );
    drop(st);
    let _ = std::fs::remove_dir_all(&dir);
}

fn rss_mb() -> f64 {
    let out = std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().unwrap_or(0.0) / 1024.0
}

fn load(n: usize, dir: &Path, seed: u64) -> (Arc<DB>, Vec<Key>) {
    let db = open_db(dir);
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let t = Instant::now();
    let mut keys: Vec<Key> = (0..n).map(|_| rand_key(&mut rng)).collect();
    keys.sort_unstable();
    keys.dedup();
    let mut wo = WriteOptions::default();
    wo.disable_wal(true);
    for chunk in keys.chunks(50_000) {
        let mut b = WriteBatch::default();
        for k in chunk {
            b.put(k, value_for(k, 0));
        }
        db.write_opt(b, &wo).unwrap();
    }
    db.flush().unwrap();
    eprintln!("  loaded {} recs in {:.1}s", keys.len(), t.elapsed().as_secs_f64());
    (db, keys)
}

fn us(x: f64, n: u64) -> f64 {
    x * 1e6 / n as f64
}

/// Incremental benchmark: `blocks` blocks of B changes (B/2 deletions of random live keys, rest inserts).
fn bench_blocks(st: &Store, mut tree: Option<&mut Tree>, live: &mut Vec<Key>, b: usize, blocks: usize, rng: &mut ChaCha8Rng, label: &str) {
    let (mut tp, mut tt, mut tw) = (0.0, 0.0, 0.0);
    let c0 = ctr();
    let mut nchg = 0u64;
    let mut max_blk = 0f64;
    for blk in 0..blocks {
        let nd = if b == 1 { blk % 2 } else { b / 2 };
        let ni = b - nd;
        let mut del = Vec::with_capacity(nd);
        for _ in 0..nd {
            let i = rng.gen_range(0..live.len());
            del.push(live.swap_remove(i));
        }
        let ins: Vec<(Key, u64)> = (0..ni).map(|_| (rand_key(rng), 0)).collect();
        live.extend(ins.iter().map(|x| x.0));
        let (p, t, w) = apply_block(st, tree.as_deref_mut(), &ins, &del, &[]);
        tp += p;
        tt += t;
        tw += w;
        max_blk = max_blk.max(p + t + w);
        nchg += b as u64;
    }
    let c1 = ctr();
    let tot = tp + tt + tw;
    println!(
        "{label} B={b} blocks={blocks}: total={:.2}us/chg (prep {:.2} tree {:.2} write {:.2}) => {:.0} chg/s | per-blk avg {:.3}ms max {:.3}ms | /chg: leafH {:.1} branchH {:.1} seeks {:.2} rows {:.1} | region-read {:.2}us/chg (seek {:.2})",
        us(tot, nchg),
        us(tp, nchg),
        us(tt, nchg),
        us(tw, nchg),
        nchg as f64 / tot,
        tot * 1e3 / blocks as f64,
        max_blk * 1e3,
        (c1.lh - c0.lh) as f64 / nchg as f64,
        (c1.bh - c0.bh) as f64 / nchg as f64,
        (c1.seeks - c0.seeks) as f64 / nchg as f64,
        (c1.reads - c0.reads) as f64 / nchg as f64,
        (c1.rns - c0.rns) as f64 / 1e3 / nchg as f64,
        (c1.sns - c0.sns) as f64 / 1e3 / nchg as f64,
    );
}

fn run(n: usize, worst: bool) {
    let dir = fresh_dir(&format!("run_{n}"));
    let (db, keys) = load(n, &dir, 11);
    let mut live = keys;
    let st = Store { db: db.clone(), cache: true, off: 32 };
    let t = Instant::now();
    let reference = reference_from_db(&db);
    println!("N={n} reference root_from_sorted_entries over DB (consensus code, 1 thread): {:.2}s", t.elapsed().as_secs_f64());
    // Rebuild timing and memory
    for (s, cache, th) in [(32, true, 1), (32, false, 1), (32, true, 8), (32, false, 8), (16, true, 8), (64, true, 8)] {
        let st2 = Store { db: db.clone(), cache, off: 32 };
        let r0 = rss_mb();
        let t = Instant::now();
        let tree = rebuild(&st2, s, th);
        let el = t.elapsed().as_secs_f64();
        assert_eq!(tree.tree_root(), reference, "rebuild mismatch");
        println!(
            "REBUILD N={n} S={s} leafcache={cache} threads={th}: {:.2}s ({:.0} ns/rec) nodes={} unary={} ({:.2}*N/S) node_size={}B arena={:.1}MB (cap {:.1}MB) rss_delta={:.0}MB rss={:.0}MB",
            el,
            el * 1e9 / n as f64,
            tree.a.live(),
            unary(&tree),
            tree.a.live() as f64 * s as f64 / n as f64,
            size_of::<Node>(),
            (tree.a.live() * size_of::<Node>()) as f64 / 1048576.0,
            (tree.a.nodes.capacity() * size_of::<Node>()) as f64 / 1048576.0,
            rss_mb() - r0,
            rss_mb()
        );
    }
    let mut tree = rebuild(&st, 32, 8);
    let mut rng = ChaCha8Rng::seed_from_u64(99);
    for b in [1usize, 10, 100, 1000] {
        let blocks = (if b == 1 { 5000 } else { 100_000 / b }).max(50);
        bench_blocks(&st, Some(&mut tree), &mut live, b, blocks, &mut rng, &format!("TREE N={n} S=32 cache=1"));
    }
    {
        let st_nc = Store { db: db.clone(), cache: false, off: 32 };
        bench_blocks(&st_nc, Some(&mut tree), &mut live, 100, 1000, &mut rng, &format!("TREE N={n} S=32 cache=0"));
        bench_blocks(&st_nc, Some(&mut tree), &mut live, 1000, 100, &mut rng, &format!("TREE N={n} S=32 cache=0"));
    }
    let t = Instant::now();
    let reference = reference_from_db(&db);
    assert_eq!(tree.tree_root(), reference, "incremental root mismatch after benches");
    println!("N={n} incremental root after all tree blocks == reference ({:.1}s check)", t.elapsed().as_secs_f64());
    for b in [1usize, 10, 100, 1000] {
        let blocks = (if b == 1 { 5000 } else { 100_000 / b }).max(50);
        bench_blocks(&st, None, &mut live, b, blocks, &mut rng, &format!("FLAT N={n}"));
    }
    // S variants for update cost
    for s in [16u64, 64] {
        let mut tr = rebuild(&st, s, 8);
        bench_blocks(&st, Some(&mut tr), &mut live, 1000, 100, &mut rng, &format!("TREE N={n} S={s} cache=1"));
        bench_blocks(&st, Some(&mut tr), &mut live, 100, 500, &mut rng, &format!("TREE N={n} S={s} cache=1"));
        assert_eq!(tr.tree_root(), reference_from_db(&db));
    }
    if worst {
        worst_case(&st, &mut live, &mut rng);
    }
    println!("maxrss={:.0}MB", maxrss_mb());
    drop(st);
    drop(db);
    let du = std::process::Command::new("du").args(["-sh", dir.to_str().unwrap()]).output().unwrap();
    println!("db size: {}", String::from_utf8_lossy(&du.stdout).trim());
    let _ = std::fs::remove_dir_all(&dir);
}

fn maxrss_mb() -> f64 {
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    ru.ru_maxrss as f64 / 1048576.0
}

fn worst_case(st: &Store, live: &mut Vec<Key>, rng: &mut ChaCha8Rng) {
    let mut tree = rebuild(st, 32, 8);
    let mut target = rand_key(rng);
    target[32..].copy_from_slice(&0u32.to_le_bytes());
    // comb: one key sharing exactly j bits for j in 0..48, plus a 10^4-key hot region sharing 48 bits.
    let mut ins: Vec<(Key, u64)> = (0..48).map(|j| (key_with_prefix(rng, &target, j, true), 0)).collect();
    let mut hot: Vec<Key> = (0..10_000).map(|_| key_with_prefix(rng, &target, 48, false)).collect();
    hot.sort_unstable();
    hot.dedup();
    ins.extend(hot.iter().map(|k| (*k, 0)));
    let t = Instant::now();
    let (p, tt, w) = apply_block(st, Some(&mut tree), &ins, &[], &[]);
    println!(
        "WORST setup block: {} inserts (comb48 + hot 10^4 @48bit) in {:.1}ms (prep {:.1} tree {:.1} write {:.1}) = {:.2}us/chg",
        ins.len(),
        t.elapsed().as_secs_f64() * 1e3,
        p * 1e3,
        tt * 1e3,
        w * 1e3,
        t.elapsed().as_secs_f64() * 1e6 / ins.len() as f64
    );
    for (mode, b) in [("hot48", 4200usize), ("spray24-48", 4200), ("hot48", 1000), ("random", 4200)] {
        let (mut tp, mut tt, mut tw, mut mx) = (0.0, 0.0, 0.0, 0.0f64);
        let blocks = 20;
        let c0 = ctr();
        for _ in 0..blocks {
            let nd = b / 2;
            let mut del = Vec::new();
            for _ in 0..nd {
                if mode == "random" {
                    let i = rng.gen_range(0..live.len());
                    del.push(live.swap_remove(i));
                } else {
                    let i = rng.gen_range(0..hot.len());
                    del.push(hot.swap_remove(i));
                }
            }
            let ins: Vec<(Key, u64)> = (0..b - nd)
                .map(|_| {
                    let k = match mode {
                        "hot48" => key_with_prefix(rng, &target, 48, false),
                        "spray24-48" => {
                            let p = rng.gen_range(24..=48);
                            key_with_prefix(rng, &target, p, p < 48)
                        }
                        _ => rand_key(rng),
                    };
                    (k, 0)
                })
                .collect();
            if mode == "random" {
                live.extend(ins.iter().map(|x| x.0));
            } else {
                hot.extend(ins.iter().map(|x| x.0));
            }
            let (p, t, w) = apply_block(st, Some(&mut tree), &ins, &del, &[]);
            tp += p;
            tt += t;
            tw += w;
            mx = mx.max(p + t + w);
        }
        let c1 = ctr();
        let n = (blocks * b) as u64;
        println!(
            "WORST {mode} B={b} x{blocks}: {:.2}us/chg (prep {:.2} tree {:.2} write {:.2}) blk avg {:.1}ms max {:.1}ms => {:.0} chg/s | /chg leafH {:.1} branchH {:.1} seeks {:.2} rows {:.1} | region-read {:.2}us/chg | nodes={}",
            us(tp + tt + tw, n),
            us(tp, n),
            us(tt, n),
            us(tw, n),
            (tp + tt + tw) * 1e3 / blocks as f64,
            mx * 1e3,
            n as f64 / (tp + tt + tw),
            (c1.lh - c0.lh) as f64 / n as f64,
            (c1.bh - c0.bh) as f64 / n as f64,
            (c1.seeks - c0.seeks) as f64 / n as f64,
            (c1.reads - c0.reads) as f64 / n as f64,
            (c1.rns - c0.rns) as f64 / 1e3 / n as f64,
            tree.a.live()
        );
        println!("   unary big nodes now: {}", unary(&tree));
    }
    // delete whole hot region in one block (merge path)
    let del: Vec<Key> = std::mem::take(&mut hot);
    let t = Instant::now();
    apply_block(st, Some(&mut tree), &[], &del, &[]);
    println!("WORST teardown: delete {} hot keys in one block: {:.1}ms", del.len(), t.elapsed().as_secs_f64() * 1e3);
    assert_eq!(tree.tree_root(), reference_from_db(&st.db), "worst-case root mismatch");
    println!("WORST root == reference OK");
}

fn diff_large(n: usize, blocks: usize, check_every: usize) {
    let dir = fresh_dir("diff_large");
    let (db, keys) = load(n, &dir, 5);
    let st = Store { db: db.clone(), cache: true, off: 32 };
    let mut live: BTreeMap<Key, u64> = keys.iter().map(|k| (*k, 0)).collect();
    let mut tree = rebuild(&st, 32, 8);
    assert_eq!(tree.tree_root(), reference_live(&live));
    let mut rng = ChaCha8Rng::seed_from_u64(77);
    let target = rand_key(&mut rng);
    let mut lv: Vec<Key> = keys;
    for blk in 0..blocks {
        let mut used = std::collections::HashSet::new();
        let mut del = Vec::new();
        for _ in 0..500 {
            let i = rng.gen_range(0..lv.len());
            let k = lv.swap_remove(i);
            used.insert(k);
            del.push(k);
        }
        let mut ins = Vec::new();
        for j in 0..500 {
            let k = match j % 4 {
                0 => key_with_prefix(&mut rng, &target, 24, false),
                1 => key_with_prefix(&mut rng, &target, 48, false),
                _ => rand_key(&mut rng),
            };
            if live.contains_key(&k) || !used.insert(k) {
                continue;
            }
            ins.push((k, 0));
        }
        let mut repl = Vec::new();
        for _ in 0..20 {
            let k = lv[rng.gen_range(0..lv.len())];
            if used.insert(k) {
                repl.push((k, blk as u64 + 1));
            }
        }
        apply_block(&st, Some(&mut tree), &ins, &del, &repl);
        for k in &del {
            live.remove(k);
        }
        for (k, s) in ins.iter().chain(repl.iter()) {
            live.insert(*k, *s);
        }
        lv.extend(ins.iter().map(|x| x.0));
        if blk % check_every == check_every - 1 || blk == blocks - 1 {
            assert_eq!(tree.tree_root(), reference_live(&live), "large mismatch at {blk}");
        }
    }
    println!("DIFF-LARGE N={n} S=32 blocks={blocks} (~1020 changes each incl. 24/48-bit hot keys + replacements), root checked every {check_every} blocks: OK");
    drop(st);
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

fn time_it(iters: u64, mut f: impl FnMut(u64)) -> f64 {
    let t = Instant::now();
    for i in 0..iters {
        f(i);
    }
    t.elapsed().as_secs_f64() * 1e9 / iters as f64
}

fn bench_hash() {
    let leaf = [7u8; 95];
    let br = [9u8; 66];
    let n = 2_000_000;
    let keyed_leaf = time_it(n, |i| {
        let mut h = QaspaUtxoLeafT32Hash::new();
        h.update(&leaf[..59]).update(&leaf[59..]).update(i.to_le_bytes());
        black_box(h.finalize());
    });
    let keyed_br = time_it(n, |i| {
        let mut h = QaspaUtxoBranchT32Hash::new();
        h.update(&br[..58]).update(i.to_le_bytes());
        black_box(h.finalize());
    });
    let p_leaf = blake2b_simd::Params::new().hash_length(32).personal(b"QaspaUtxoLeafT32").to_state();
    let p_br = blake2b_simd::Params::new().hash_length(32).personal(b"QaspaUtxoBrT32V1").to_state();
    let pers_leaf = time_it(n, |i| {
        let mut h = p_leaf.clone();
        h.update(&leaf[..87]).update(&i.to_le_bytes());
        black_box(h.finalize());
    });
    let pers_br = time_it(n, |i| {
        let mut h = p_br.clone();
        h.update(&br[..58]).update(&i.to_le_bytes());
        black_box(h.finalize());
    });
    let pers_leaf_fresh = time_it(n, |i| {
        let mut h = blake2b_simd::Params::new().hash_length(32).personal(b"QaspaUtxoLeafT32").to_state();
        h.update(&leaf[..87]).update(&i.to_le_bytes());
        black_box(h.finalize());
    });
    println!(
        "HASH ns: keyed leaf95={keyed_leaf:.0} keyed branch66={keyed_br:.0} | personal leaf95={pers_leaf:.0} (fresh params {pers_leaf_fresh:.0}) personal branch66={pers_br:.0}"
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "hash" => bench_hash(),
        "diff-small" => {
            let blocks = args[2].parse().unwrap();
            for (s, cache) in [(4u64, true), (32, false), (16, true)] {
                diff_small(s, cache, blocks, 2000);
            }
        }
        "diff-large" => diff_large(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        "e1" => e1::main(&args),
        "run" => run(args[2].parse().unwrap(), args.get(3).is_some_and(|x| x == "worst")),
        _ => panic!("usage"),
    }
}
