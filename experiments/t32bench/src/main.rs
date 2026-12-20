mod store;

use kaspa_consensus_core::{
    tx::{ScriptPublicKey, ScriptVec, TransactionOutpoint, UtxoEntry},
    utxo::{
        state_commitment::{
            PreparedTreeUpdate, TreeNode, TreeRoot, first_differing_bit, outpoint_key,
            prepare_update, root_from_sorted_entries,
        },
        utxo_diff::UtxoDiff,
    },
};
use kaspa_database::prelude::ConnBuilder;
use kaspa_hashes::{Hash, HasherBase, QaspaUtxoBranchT32Hash, QaspaUtxoLeafT32Hash};
use rand::{Rng, RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rocksdb::WriteBatch;
use std::{
    collections::HashMap,
    convert::Infallible,
    hint::black_box,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::Instant,
};
use store::{DbUtxoTreeStore, TreeRootOwner};

// Hash counters are not exported at 2985c982; kept as zero placeholders.
pub static T32_LEAF_HASHES: AtomicU64 = AtomicU64::new(0);
pub static T32_BRANCH_HASHES: AtomicU64 = AtomicU64::new(0);
pub static GETS: AtomicU64 = AtomicU64::new(0);
pub static SEEKS: AtomicU64 = AtomicU64::new(0);
pub static WRITES: AtomicU64 = AtomicU64::new(0);
pub static BATCH_OPS: AtomicU64 = AtomicU64::new(0);
pub static BATCH_BYTES: AtomicU64 = AtomicU64::new(0);

pub fn count_batch(b: &WriteBatch) {
    WRITES.fetch_add(1, Relaxed);
    BATCH_OPS.fetch_add(b.len() as u64, Relaxed);
    BATCH_BYTES.fetch_add(b.size_in_bytes() as u64, Relaxed);
}

type Rec = (TransactionOutpoint, UtxoEntry);

fn record_with_txid(rng: &mut ChaCha8Rng, txid: [u8; 32]) -> Rec {
    let mut spk = [0u8; 32];
    rng.fill_bytes(&mut spk);
    (
        TransactionOutpoint::new(Hash::from_bytes(txid), rng.gen_range(0..4)),
        UtxoEntry::new(rng.gen_range(1..1_000_000_000_000), ScriptPublicKey::new(1, ScriptVec::from_slice(&spk)), rng.gen_range(0..1_000_000_000), false),
    )
}

fn rand_record(rng: &mut ChaCha8Rng) -> Rec {
    let mut txid = [0u8; 32];
    rng.fill_bytes(&mut txid);
    record_with_txid(rng, txid)
}

/// Random txid that shares exactly the first `p` bits with `target` (bit p flipped) when flip, else at least p bits.
fn txid_with_prefix(rng: &mut ChaCha8Rng, target: &[u8; 32], p: usize, flip: bool) -> [u8; 32] {
    let mut t = [0u8; 32];
    rng.fill_bytes(&mut t);
    for bit in 0..p.min(256) {
        let mask = 0x80u8 >> (bit % 8);
        t[bit / 8] = (t[bit / 8] & !mask) | (target[bit / 8] & mask);
    }
    if flip && p < 256 {
        let mask = 0x80u8 >> (p % 8);
        t[p / 8] = (t[p / 8] & !mask) | (!target[p / 8] & mask);
    }
    t
}

fn hashes() -> (u64, u64) {
    (T32_LEAF_HASHES.load(Relaxed), T32_BRANCH_HASHES.load(Relaxed))
}

fn gen_sorted(n: usize, seed: u64) -> Vec<Rec> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut v: Vec<Rec> = (0..n).map(|_| rand_record(&mut rng)).collect();
    v.sort_unstable_by_key(|(o, _)| outpoint_key(o));
    v.dedup_by_key(|(o, _)| outpoint_key(o));
    v
}

/// Same algorithm as root_from_sorted_entries, but collects all nodes (for bulk population).
fn nodes_from_sorted(entries: &[Rec]) -> PreparedTreeUpdate {
    let mut nodes = HashMap::with_capacity(entries.len() * 2);
    let mut root = TreeRoot::empty();
    let mut previous: Option<[u8; 36]> = None;
    let mut frontier: Vec<(u16, Hash)> = Vec::new();
    let mut put = |n: TreeNode, nodes: &mut HashMap<Hash, TreeNode>| {
        let h = n.hash();
        nodes.insert(h, n);
        h
    };
    for (o, e) in entries {
        let key = outpoint_key(o);
        let next = put(TreeNode::Leaf { outpoint: *o, entry: e.clone() }, &mut nodes);
        if let Some(prev) = previous {
            let split = first_differing_bit(&prev, &key).unwrap();
            while frontier.last().is_some_and(|(b, _)| *b > split) {
                let (b, left) = frontier.pop().unwrap();
                root.node = put(TreeNode::Branch { split_bit: b, left, right: root.node }, &mut nodes);
            }
            frontier.push((split, root.node));
        }
        root.node = next;
        root.records += 1;
        previous = Some(key);
    }
    while let Some((b, left)) = frontier.pop() {
        root.node = put(TreeNode::Branch { split_bit: b, left, right: root.node }, &mut nodes);
    }
    PreparedTreeUpdate { root, nodes }
}

// ---------------------------------------------------------------- 1. build
fn bench_build(n: usize) {
    let t = Instant::now();
    let v = gen_sorted(n, 1);
    let gen_s = t.elapsed().as_secs_f64();
    let n = v.len();
    // leaf hashing only
    let (l0, b0) = hashes();
    let t = Instant::now();
    let mut acc = 0u8;
    for (o, e) in &v {
        acc ^= TreeNode::Leaf { outpoint: *o, entry: e.clone() }.hash().as_bytes()[0];
    }
    black_box(acc);
    let leaf_s = t.elapsed().as_secs_f64();
    let (l1, b1) = hashes();
    let t = Instant::now();
    let root = root_from_sorted_entries(v.iter().cloned().map(Ok::<_, Infallible>)).unwrap();
    let root_s = t.elapsed().as_secs_f64();
    let (l2, b2) = hashes();
    black_box(root);
    println!(
        "BUILD n={n} gen+sort={gen_s:.2}s leaf_only: {:.1} ns/leaf ({} hashes) | root_from_sorted_entries: {:.3}s = {:.1} ns/record, leaf_hashes={} branch_hashes={} total={} => {:.1} ns/hash avg; branch-part ~{:.1} ns/branch",
        leaf_s * 1e9 / n as f64,
        l1 - l0 + b1 - b0,
        root_s,
        root_s * 1e9 / n as f64,
        l2 - l1,
        b2 - b1,
        l2 - l1 + b2 - b1,
        root_s * 1e9 / (l2 - l1 + b2 - b1) as f64,
        (root_s - leaf_s) * 1e9 / (b2 - b1) as f64,
    );
}

// ---------------------------------------------------------------- 2/3. incremental
trait Backend {
    fn apply(&mut self, root: TreeRoot, diff: &UtxoDiff) -> (TreeRoot, f64, f64);
    fn stats(&self) -> String {
        String::new()
    }
}

struct Mem {
    nodes: HashMap<Hash, TreeNode>,
}
impl Backend for Mem {
    fn apply(&mut self, root: TreeRoot, diff: &UtxoDiff) -> (TreeRoot, f64, f64) {
        let t = Instant::now();
        let nodes = &self.nodes;
        let up = prepare_update(root, diff, |h| {
            GETS.fetch_add(1, Relaxed);
            nodes.get(&h).cloned().ok_or(())
        })
        .unwrap();
        let prep = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let r = up.root;
        BATCH_OPS.fetch_add(up.nodes.len() as u64, Relaxed);
        WRITES.fetch_add(1, Relaxed);
        self.nodes.extend(up.nodes); // no refcount/GC: minimal in-memory baseline
        (r, prep, t.elapsed().as_secs_f64())
    }
}

struct Rocks {
    store: DbUtxoTreeStore,
    db: std::sync::Arc<kaspa_database::prelude::DB>,
    seq: u64,
}
impl Backend for Rocks {
    fn apply(&mut self, root: TreeRoot, diff: &UtxoDiff) -> (TreeRoot, f64, f64) {
        let t = Instant::now();
        let up = prepare_update(root, diff, |h| self.store.node(h)).unwrap();
        let prep = t.elapsed().as_secs_f64();
        let t = Instant::now();
        self.seq += 1;
        let mut tx = self.store.transaction(WriteBatch::default()).unwrap();
        tx.set_root(TreeRootOwner::Virtual, self.seq.into(), &up).unwrap();
        tx.commit().unwrap();
        (up.root, prep, t.elapsed().as_secs_f64())
    }
    fn stats(&self) -> String {
        let s = self.db.property_value("rocksdb.options-statistics").ok().flatten().unwrap_or_default();
        let want = [
            "rocksdb.number.keys.read ",
            "rocksdb.number.keys.written ",
            "rocksdb.block.cache.miss ",
            "rocksdb.block.cache.hit ",
            "rocksdb.bytes.written ",
            "rocksdb.wal.bytes ",
            "rocksdb.compact.write.bytes ",
            "rocksdb.flush.write.bytes ",
            "rocksdb.memtable.hit ",
            "rocksdb.memtable.miss ",
        ];
        s.lines().filter(|l| want.iter().any(|w| l.starts_with(w))).map(|l| l.replace(" COUNT : ", "=")).collect::<Vec<_>>().join(" ")
    }
}

fn parse_stats(s: &str) -> HashMap<String, u64> {
    s.split_whitespace().filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.to_string(), v.parse().unwrap_or(0))).collect()
}

struct Snap(u64, u64, u64, u64, u64, u64);
fn snap() -> Snap {
    let (l, b) = hashes();
    Snap(l, b, GETS.load(Relaxed), BATCH_OPS.load(Relaxed), BATCH_BYTES.load(Relaxed), WRITES.load(Relaxed))
}

fn make_backend(kind: &str, base: &[Rec], dir: &std::path::Path) -> Box<dyn Backend> {
    let up = nodes_from_sorted(base);
    match kind {
        "mem" => Box::new(Mem { nodes: up.nodes }),
        _ => {
            // ConnBuilder-equivalent options (Default preset, parallelism 4, 64 MB, 256 files) + E3 deviations:
            // BLOOM=1 (10-bit bloom), BCACHE=<bytes> LRU block cache, DIRECT=1 use_direct_reads.
            let mut o = rocksdb::Options::default();
            kaspa_database::prelude::RocksDbPreset::Default.apply_to_options(&mut o, 4, 64 * 1024 * 1024, None);
            o.set_max_open_files(256);
            o.create_if_missing(true);
            if std::env::var("NOSTATS").is_err() {
                o.enable_statistics();
            }
            if std::env::var("DIRECT").is_ok_and(|v| v == "1") {
                o.set_use_direct_reads(true);
            }
            let mut t = rocksdb::BlockBasedOptions::default();
            if let Ok(b) = std::env::var("BCACHE") {
                t.set_block_cache(&rocksdb::Cache::new_lru_cache(b.parse().unwrap()));
            }
            if std::env::var("BLOOM").is_ok_and(|v| v == "1") {
                t.set_bloom_filter(10.0, false);
            }
            o.set_block_based_table_factory(&t);
            let inner = rocksdb::DBWithThreadMode::<rocksdb::MultiThreaded>::open(&o, dir).unwrap();
            let db = std::sync::Arc::new(kaspa_database::prelude::DB::new(inner, kaspa_utils::fd_budget::acquire_guard(256).unwrap()));
            let store = DbUtxoTreeStore::new(db.clone());
            let t = Instant::now();
            let mut tx = store.transaction(WriteBatch::default()).unwrap();
            tx.set_root(TreeRootOwner::Virtual, 0u64.into(), &up).unwrap();
            tx.commit().unwrap();
            db.flush().unwrap();
            db.compact_range(None::<&[u8]>, None::<&[u8]>);
            eprintln!("  rocks populate {} nodes in {:.1}s", up.nodes.len(), t.elapsed().as_secs_f64());
            evict(dir);
            Box::new(Rocks { store, db, seq: 0 })
        }
    }
}

fn report(label: &str, changes: u64, prep: f64, commit: f64, s0: &Snap, s1: &Snap, be: &dyn Backend, st0: &HashMap<String, u64>) {
    let c = changes as f64;
    let st1 = parse_stats(&be.stats());
    let d = |k: &str| st1.get(k).copied().unwrap_or(0).saturating_sub(st0.get(k).copied().unwrap_or(0)) as f64 / c;
    let rocks = if st1.is_empty() {
        String::new()
    } else {
        format!(
            " | rocksdb/chg: keys.read={:.1} keys.written={:.1} memtable.hit={:.1} memtable.miss={:.1} bc.hit={:.1} bc.miss={:.2} wal.bytes={:.0} flush.bytes={:.0} compact.bytes={:.0}",
            d("rocksdb.number.keys.read"),
            d("rocksdb.number.keys.written"),
            d("rocksdb.memtable.hit"),
            d("rocksdb.memtable.miss"),
            d("rocksdb.block.cache.hit"),
            d("rocksdb.block.cache.miss"),
            d("rocksdb.wal.bytes"),
            d("rocksdb.flush.write.bytes"),
            d("rocksdb.compact.write.bytes"),
        )
    };
    println!(
        "{label}: changes={changes} prep={:.2}us/chg commit={:.2}us/chg total={:.2}us/chg => {:.0} chg/s | leaf_h={:.2} branch_h={:.2} /chg | app_gets={:.1} batch_ops={:.1} batch_bytes={:.0} /chg, writes/blk={:.1}{rocks}",
        prep * 1e6 / c,
        commit * 1e6 / c,
        (prep + commit) * 1e6 / c,
        c / (prep + commit),
        (s1.0 - s0.0) as f64 / c,
        (s1.1 - s0.1) as f64 / c,
        (s1.2 - s0.2) as f64 / c,
        (s1.3 - s0.3) as f64 / c,
        (s1.4 - s0.4) as f64 / c,
        (s1.5 - s0.5) as f64,
    );
}

/// Steady-state blocks: per block B/2 random removals of live UTXOs + B/2 fresh additions.
fn bench_incr(kind: &str, n: usize, b: usize, blocks: usize, dir: &std::path::Path) {
    let mut live = gen_sorted(n, 2);
    let mut root = root_from_sorted_entries(live.iter().cloned().map(Ok::<_, Infallible>)).unwrap();
    let mut be = make_backend(kind, &live, dir);
    let mut rng = ChaCha8Rng::seed_from_u64(3);
    // warm-up 2 blocks
    let (mut prep, mut commit) = (0.0, 0.0);
    let mut st0 = HashMap::new();
    let mut s0 = snap();
    for blk in 0..blocks + 2 {
        if blk == 2 {
            prep = 0.0;
            commit = 0.0;
            s0 = snap();
            st0 = parse_stats(&be.stats());
        }
        let mut remove = HashMap::new();
        for _ in 0..b / 2 {
            let i = rng.gen_range(0..live.len());
            let r = live.swap_remove(i);
            remove.insert(r.0, r.1);
        }
        let mut add = HashMap::new();
        for _ in 0..b / 2 {
            let r = rand_record(&mut rng);
            live.push(r.clone());
            add.insert(r.0, r.1);
        }
        let (r, p, c) = be.apply(root, &UtxoDiff::new(add, remove));
        root = r;
        prep += p;
        commit += c;
    }
    let s1 = snap();
    report(&format!("INCR {kind} N={n} B={b} blocks={blocks}"), (blocks * b) as u64, prep, commit, &s0, &s1, be.as_ref(), &st0);
}

/// Grinding model: a "comb" of keys sharing exactly 0..P bits with a target txid gives the
/// target path depth ~P regardless of N; then each block adds B keys sharing >=P bits with
/// the target, then removes them. Compare with random keys (P=0).
fn bench_depth(kind: &str, n: usize, p: usize, b: usize, rounds: usize, dir: &std::path::Path) {
    let live = gen_sorted(n, 2);
    let mut rng = ChaCha8Rng::seed_from_u64(4);
    let mut target = [0u8; 32];
    rng.fill_bytes(&mut target);
    let mut base = live.clone();
    for j in 0..p {
        let t = txid_with_prefix(&mut rng, &target, j, true);
        base.push(record_with_txid(&mut rng, t));
    }
    base.sort_unstable_by_key(|(o, _)| outpoint_key(o));
    base.dedup_by_key(|(o, _)| outpoint_key(o));
    let mut root = root_from_sorted_entries(base.iter().cloned().map(Ok::<_, Infallible>)).unwrap();
    let mut be = make_backend(kind, &base, dir);
    let (mut prep, mut commit) = (0.0, 0.0);
    let mut st0 = HashMap::new();
    let mut s0 = snap();
    let mut depth_sum = 0usize;
    for round in 0..rounds + 1 {
        if round == 1 {
            prep = 0.0;
            commit = 0.0;
            s0 = snap();
            st0 = parse_stats(&be.stats());
        }
        let batch: Vec<Rec> = (0..b).map(|_| {
            let t = txid_with_prefix(&mut rng, &target, p, false);
            record_with_txid(&mut rng, t)
        }).collect();
        let add: HashMap<_, _> = batch.iter().cloned().collect();
        let (r, pp, c) = be.apply(root, &UtxoDiff::new(add, HashMap::new()));
        root = r;
        prep += pp;
        commit += c;
        let (r, pp, c) = be.apply(root, &UtxoDiff::new(HashMap::new(), batch.iter().cloned().collect()));
        root = r;
        prep += pp;
        commit += c;
        if round == 0 {
            // measure depth of one batch key in the merged tree via a mem path walk
            let mut all = base.clone();
            all.extend(batch.iter().cloned());
            all.sort_unstable_by_key(|(o, _)| outpoint_key(o));
            let up = nodes_from_sorted(&all);
            let key = outpoint_key(&batch[0].0);
            let mut h = up.root.node;
            while let Some(TreeNode::Branch { split_bit, left, right }) = up.nodes.get(&h) {
                depth_sum += 1;
                h = if kaspa_consensus_core::utxo::state_commitment::key_bit(&key, *split_bit).unwrap() { *right } else { *left };
            }
        }
    }
    let s1 = snap();
    report(&format!("DEPTH {kind} N={n} P={p} depth~{depth_sum} B={b} rounds={rounds}"), (rounds * b * 2) as u64, prep, commit, &s0, &s1, be.as_ref(), &st0);
}

// ---------------------------------------------------------------- 4. primitives
fn time_it(iters: u64, mut f: impl FnMut(u64)) -> f64 {
    let mut best = f64::MAX;
    for _ in 0..5 {
        let t = Instant::now();
        for i in 0..iters {
            f(i);
        }
        best = best.min(t.elapsed().as_secs_f64() * 1e9 / iters as f64);
    }
    best
}

fn bench_prims() {
    use sha2::Digest;
    use sha3::digest::{ExtendableOutput, Update, XofReader};
    let iters = 1_000_000;
    let mut data = vec![0u8; 256];
    ChaCha8Rng::seed_from_u64(9).fill_bytes(&mut data);
    println!("PRIM ns/hash (best of 5 x {iters}); size = payload bytes");
    for size in [66usize, 95, 128, 150] {
        let d = &data[..size];
        let b256 = time_it(iters, |i| {
            let mut x = d.to_vec();
            x[0] = i as u8;
            black_box(blake2b_simd::Params::new().hash_length(32).hash(black_box(&x)));
        });
        let base = time_it(iters, |i| {
            let mut x = d.to_vec();
            x[0] = i as u8;
            black_box(black_box(&x));
        });
        let mut run = |name: &str, f: &mut dyn FnMut(&[u8])| {
            let t = time_it(iters, |i| {
                let mut x = [0u8; 256];
                x[..size].copy_from_slice(d);
                x[0] = i as u8;
                f(black_box(&x[..size]));
            });
            println!("  size={size:3} {name:28} {t:7.1}");
        };
        let _ = (b256, base);
        run("blake2b-256", &mut |x| {
            black_box(blake2b_simd::Params::new().hash_length(32).hash(x));
        });
        run("blake2b-256 keyed (Qaspa T32)", &mut |x| {
            let mut h = QaspaUtxoBranchT32Hash::new();
            h.update(x);
            black_box(h.finalize());
        });
        run("blake2b-384", &mut |x| {
            black_box(blake2b_simd::Params::new().hash_length(48).hash(x));
        });
        run("blake2b-512", &mut |x| {
            black_box(blake2b_simd::blake2b(x));
        });
        run("shake256 (64B out)", &mut |x| {
            let mut h = sha3::Shake256::default();
            h.update(x);
            let mut out = [0u8; 64];
            h.finalize_xof().read(&mut out);
            black_box(out);
        });
        run("sha3-256", &mut |x| {
            black_box(sha3::Sha3_256::digest(x));
        });
        run("sha256", &mut |x| {
            black_box(sha2::Sha256::digest(x));
        });
    }
    // exact T32 node hashes as used
    let mut rng = ChaCha8Rng::seed_from_u64(10);
    let (o, e) = rand_record(&mut rng);
    let leaf = TreeNode::Leaf { outpoint: o, entry: e };
    let br = TreeNode::Branch { split_bit: 17, left: Hash::from_bytes([1; 32]), right: Hash::from_bytes([2; 32]) };
    println!("  T32 TreeNode::Leaf.hash()  (95B record) {:7.1}", time_it(iters, |_| {
        black_box(black_box(&leaf).hash());
    }));
    println!("  T32 TreeNode::Branch.hash() (66B)       {:7.1}", time_it(iters, |_| {
        black_box(black_box(&br).hash());
    }));
    let _ = QaspaUtxoLeafT32Hash::new();
}

// ---------------------------------------------------------------- 5. PQ signatures
fn bench_pq() {
    use kaspa_mldsa::{MlDsaLevel, generate_keypair, sign, verify};
    let msg = [7u8; 32];
    println!("PQ us/op (best of 5)");
    for level in [MlDsaLevel::Level2, MlDsaLevel::Level3, MlDsaLevel::Level5] {
        let kp = generate_keypair(level).unwrap();
        let sig = sign(&msg, &kp.secret_key).unwrap();
        assert!(verify(&msg, &sig, &kp.public_key));
        let s = time_it(2000, |i| {
            let mut m = msg;
            m[..8].copy_from_slice(&i.to_le_bytes());
            black_box(sign(black_box(&m), &kp.secret_key).unwrap());
        });
        let v = time_it(2000, |_| {
            black_box(verify(black_box(&msg), &sig, &kp.public_key));
        });
        println!("  ML-DSA {level:?}: sign {:.1} us, verify {:.1} us", s / 1e3, v / 1e3);
    }
    fn slh<P: slh_dsa::ParameterSet + slh_dsa::VerifyingKeyLen>(name: &str, n: usize) {
        let seed = vec![3u8; n];
        let sk = slh_dsa::SigningKey::<P>::slh_keygen_internal(&seed, &seed, &seed);
        let vk: &slh_dsa::VerifyingKey<P> = sk.as_ref();
        let msg = [7u8; 32];
        let sig = sk.slh_sign_internal(&[&msg], None);
        vk.slh_verify_internal(&[&msg], &sig).unwrap();
        let s = time_it(3, |_| {
            black_box(sk.slh_sign_internal(&[black_box(&msg)], None));
        });
        let v = time_it(200, |_| {
            black_box(vk.slh_verify_internal(&[black_box(&msg)], &sig).is_ok());
        });
        println!("  SLH-DSA {name}: sign {:.1} us, verify {:.1} us, sig {} B", s / 1e3, v / 1e3, sig.to_vec().len());
    }
    slh::<slh_dsa::Sha2_128s>("SHA2-128s", 16);
    slh::<slh_dsa::Sha2_192s>("SHA2-192s", 24);
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let num = |i: usize| a[i].replace('_', "").parse::<usize>().unwrap();
    let dir = tempfile::Builder::new().prefix("t32db").tempdir_in(std::env::var("BENCH_DIR").unwrap_or("/tmp".into())).unwrap();
    match a[1].as_str() {
        "build" => bench_build(num(2)),
        "incr" => bench_incr(&a[2], num(3), num(4), num(5), dir.path()),
        "depth" => bench_depth(&a[2], num(3), num(4), num(5), num(6), dir.path()),
        "prims" => bench_prims(),
        "pq" => bench_pq(),
        _ => panic!("unknown"),
    }
}

/// Per-file page-cache eviction of this process's own DB files (Linux fadvise DONTNEED).
fn evict(dir: &std::path::Path) {
    #[cfg(target_os = "linux")]
    for e in std::fs::read_dir(dir).unwrap() {
        use std::os::fd::AsRawFd;
        let p = e.unwrap().path();
        if let Ok(f) = std::fs::File::open(&p) {
            unsafe { libc::posix_fadvise(f.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
        }
    }
    let _ = dir;
}
