//! E1/E2 on Linux: tx-shaped workload, BASE (MuHash node) vs T32 (BASE + region reads + tree).
use super::*;
use std::collections::{HashMap, HashSet};

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
/// Outpoint (tx counter t, output o) -> canonical key; txid is a pseudo-random 32-byte value.
fn ukey(t: u64, o: u32) -> Key {
    let mut k = [0u8; 36];
    let w0 = mix(t);
    k[0..8].copy_from_slice(&w0.to_be_bytes());
    for i in 1..4 {
        k[i * 8..i * 8 + 8].copy_from_slice(&mix(w0 ^ (i as u64) << 56).to_le_bytes());
    }
    k[32..].copy_from_slice(&o.to_le_bytes());
    k
}
fn value(k: &Key, hashed: bool) -> Vec<u8> {
    if hashed { value_for(k, 0) } else { tail_of(&entry_for(k, 0)) }
}

struct Live {
    t: u64,
    bits: Vec<u64>,
    count: u64,
}
impl Live {
    fn get(&self, i: u64) -> bool {
        self.bits.get((i / 64) as usize).is_some_and(|w| w >> (i % 64) & 1 == 1)
    }
    fn set(&mut self, i: u64, v: bool) {
        let w = (i / 64) as usize;
        if w >= self.bits.len() {
            self.bits.resize(w + 1024, 0);
        }
        let was = self.bits[w] >> (i % 64) & 1 == 1;
        if v { self.bits[w] |= 1 << (i % 64) } else { self.bits[w] &= !(1 << (i % 64)) }
        if was != v {
            if v { self.count += 1 } else { self.count -= 1 }
        }
    }
    fn save(&self, p: &Path) {
        let mut v = self.t.to_le_bytes().to_vec();
        for w in &self.bits {
            v.extend_from_slice(&w.to_le_bytes());
        }
        std::fs::write(p, v).unwrap();
    }
    fn load(p: &Path) -> Self {
        let v = std::fs::read(p).unwrap();
        let t = u64::from_le_bytes(v[..8].try_into().unwrap());
        let bits: Vec<u64> = v[8..].chunks(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect();
        let count = bits.iter().map(|w| w.count_ones() as u64).sum();
        Self { t, bits, count }
    }
    /// Spend a random committed UTXO (created before this block: t < limit).
    fn spend(&mut self, rng: &mut ChaCha8Rng, limit: u64) -> Key {
        loop {
            let t = rng.gen_range(0..limit);
            let o = rng.gen_range(0..2u64);
            if self.get(2 * t + o) {
                self.set(2 * t + o, false);
                return ukey(t, o as u32);
            }
        }
    }
    fn create(&mut self, m: u32) -> Vec<Key> {
        let t = self.t;
        self.t += 1;
        (0..m)
            .map(|o| {
                self.set(2 * t + o as u64, true);
                ukey(t, o)
            })
            .collect()
    }
}

fn state_path(dir: &Path) -> PathBuf {
    dir.with_extension("live")
}

pub fn evict(dir: &Path) {
    use std::os::fd::AsRawFd;
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_file() {
            if let Ok(f) = std::fs::File::open(&p) {
                #[cfg(target_os = "linux")]
                unsafe {
                    libc::posix_fadvise(f.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED)
                };
                #[cfg(not(target_os = "linux"))]
                let _ = f.as_raw_fd();
            }
        }
    }
}

fn proc_read_bytes() -> u64 {
    std::fs::read_to_string("/proc/self/io")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("read_bytes:")).map(|l| l[11..].trim().parse().unwrap()))
        .unwrap_or(0)
}
fn du(p: &Path) -> String {
    let o = std::process::Command::new("du").args(["-sh", p.to_str().unwrap()]).output().unwrap();
    String::from_utf8_lossy(&o.stdout).split_whitespace().next().unwrap_or("?").to_string()
}

fn load_cmd(dir: &Path, n: u64, hashed: bool) {
    let t0 = Instant::now();
    let th = 8u64;
    let mut keys: Vec<Key> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..th).map(|i| sc.spawn(move || (i * n / th..(i + 1) * n / th).map(|t| ukey(t, 0)).collect::<Vec<_>>())).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    keys.sort_unstable();
    eprintln!("  keys generated+sorted {:.1}s", t0.elapsed().as_secs_f64());
    let opts = db_options();
    let db = Arc::new(DB::open(&opts, dir).unwrap());
    let sst = dir.with_extension("sst");
    std::fs::create_dir_all(&sst).unwrap();
    let per = (keys.len() as u64).div_ceil(th) as usize;
    let files: Vec<PathBuf> = std::thread::scope(|sc| {
        let hs: Vec<_> = keys
            .chunks(per)
            .enumerate()
            .map(|(i, ch)| {
                let opts = &opts;
                let sst = &sst;
                sc.spawn(move || {
                    let mut out = Vec::new();
                    for (j, sub) in ch.chunks(4_000_000).enumerate() {
                        let p = sst.join(format!("{i:02}_{j:04}.sst"));
                        let mut w = rocksdb::SstFileWriter::create(opts);
                        w.open(&p).unwrap();
                        for k in sub {
                            w.put(k, value(k, hashed)).unwrap();
                        }
                        w.finish().unwrap();
                        out.push(p);
                    }
                    out
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let mut io = rocksdb::IngestExternalFileOptions::default();
    io.set_move_files(true);
    db.ingest_external_file_opts(&io, files).unwrap();
    let _ = std::fs::remove_dir_all(&sst);
    let probe = ukey(n / 2, 0);
    let first: Vec<u8> = db.iterator(rocksdb::IteratorMode::Start).next().unwrap().unwrap().0.to_vec();
    assert!(db.get(probe).unwrap().is_some(), "probe get failed; first key {:x?} keys0 {:x?} probe {:x?}", first, keys[0], probe);
    let mut live = Live { t: n, bits: vec![0; (2 * n as usize).div_ceil(64) + 1024], count: 0 };
    for t in 0..n {
        live.set(2 * t, true);
    }
    live.save(&state_path(dir));
    println!("LOAD N={n} hashed_layout={hashed} in {:.1}s, db size {}", t0.elapsed().as_secs_f64(), du(dir));
}

fn find_region(tree: &Tree, key: &Key) -> Option<(Key, u16)> {
    let (mut c, mut pk, mut d) = (tree.root, [0u8; 36], 0u16);
    loop {
        match c {
            Child::Big(i) => {
                let n = &tree.a.nodes[i as usize];
                let t = n.split;
                if fdb(key, &n.prefix) < t {
                    return None;
                }
                let b = bit(key, t);
                pk = n.prefix;
                setbit(&mut pk, t, b);
                d = t + 1;
                c = n.kids[b as usize];
            }
            _ => return Some((bounds(&pk, d).0, d)),
        }
    }
}

fn read_db_region(st: &Store, it: &mut RawIt<'_>, lo: &Key, d: u16) -> Vec<(Key, Hash)> {
    let (_, hi) = bounds(lo, d);
    it.seek(lo);
    let mut v = Vec::with_capacity(40);
    while it.valid() {
        let k: Key = it.key().unwrap().try_into().unwrap();
        if hi.is_some_and(|h| k >= h) {
            break;
        }
        v.push((k, st.lh(&k, it.value().unwrap())));
        it.next();
    }
    v
}

fn pct(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() as f64 - 1.0) * p).round() as usize]
}

#[derive(Default)]
struct Ph {
    get: f64,
    regions: f64,
    mu: f64,
    lh: f64,
    tree: f64,
    write: f64,
}

fn run_cmd(a: &[String]) {
    let dir = PathBuf::from(&a[3]);
    let t32 = a[4] == "t32";
    let par = a[5] == "par";
    let cons = a[6] == "cons";
    let target: usize = a[7].parse().unwrap();
    let secs: f64 = a[8].parse().unwrap();
    let s: u64 = a[9].parse().unwrap();
    let hashed = a[10] == "h";
    let cache = hashed && a.get(11).is_none_or(|x| x == "1");
    let label = a[2].clone();
    let db = Arc::new(DB::open(&db_options(), &dir).unwrap());
    let st = Store { db: db.clone(), cache, off: if hashed { 32 } else { 0 } };
    let mut live = Live::load(&state_path(&dir));
    let warm = std::env::var("NOEVICT").is_ok();
    if !warm {
        evict(&dir);
    }
    let mut tree = None;
    if t32 {
        let t = Instant::now();
        let r0 = proc_read_bytes();
        let tr = rebuild(&st, s, 8);
        println!(
            "  [{label}] startup rebuild 8 threads: {:.1}s, read {:.0} MB/s, nodes={} ({:.0} MB), records={}",
            t.elapsed().as_secs_f64(),
            (proc_read_bytes() - r0) as f64 / 1e6 / t.elapsed().as_secs_f64(),
            tr.a.live(),
            (tr.a.live() * size_of::<Node>()) as f64 / 1e6,
            tr.a.count(tr.root)
        );
        tree = Some(tr);
        if !warm {
            evict(&dir);
        }
    }
    let mut rng = ChaCha8Rng::seed_from_u64(live.t);
    let mut ph = Ph::default();
    let (mut nchg, mut ntx, mut blocks) = (0u64, 0u64, 0u64);
    let mut bt: Vec<f64> = Vec::new();
    let r0 = proc_read_bytes();
    let c0 = ctr();
    let start = Instant::now();
    let initial = live.count;
    println!("  live UTXOs at start: {initial}");
    while start.elapsed().as_secs_f64() < secs {
        if live.count * 10 < initial * 8 {
            println!("  stopped early after {:.0}s: live set shrank below 80% (consolidation drains it)", start.elapsed().as_secs_f64());
            break;
        }
        // ---- block generation (untimed)
        let mut ins: Vec<Key> = Vec::new();
        let mut outs: Vec<Key> = Vec::new();
        let mut tx = 0;
        let limit = live.t;
        while ins.len() + outs.len() < target {
            let (k, m) = if cons { (50, 1) } else { (rng.gen_range(1..=2), rng.gen_range(1..=2u32)) };
            for _ in 0..k {
                ins.push(live.spend(&mut rng, limit));
            }
            outs.extend(live.create(m));
            tx += 1;
        }
        let out_tails: Vec<Vec<u8>> = outs.iter().map(|k| tail_of(&entry_for(k, 0))).collect();
        let mut blk = 0.0;
        // ---- A: input gets (+ region prefetch in par mode)
        let t = Instant::now();
        let mut pre: Prefetch = HashMap::new();
        let vals: Vec<Vec<u8>> = if !par {
            ins.iter().map(|k| db.get(k).unwrap().expect("missing input")).collect()
        } else {
            let regions: Vec<(Key, u16)> = match &tree {
                Some(tr) => {
                    let set: HashSet<(Key, u16)> = ins.iter().chain(outs.iter()).filter_map(|k| find_region(tr, k)).collect();
                    set.into_iter().collect()
                }
                None => Vec::new(),
            };
            let th = 8;
            let (vals, maps): (Vec<Vec<Vec<u8>>>, Vec<Prefetch>) = std::thread::scope(|sc| {
                let hs: Vec<_> = (0..th)
                    .map(|i| {
                        let (ins, regions, st, db) = (&ins, &regions, &st, &db);
                        sc.spawn(move || {
                            let gi = ins.len().div_ceil(th);
                            let v: Vec<Vec<u8>> = ins.iter().skip(i * gi).take(gi).map(|k| db.get(k).unwrap().expect("missing")).collect();
                            let mut m = HashMap::new();
                            if !regions.is_empty() {
                                let mut it = st.db.raw_iterator();
                                let ri = regions.len().div_ceil(th);
                                for (lo, d) in regions.iter().skip(i * ri).take(ri) {
                                    m.insert((*lo, *d), read_db_region(st, &mut it, lo, *d));
                                }
                            }
                            (v, m)
                        })
                    })
                    .collect();
                hs.into_iter().map(|h| h.join().unwrap()).unzip()
            });
            for m in maps {
                pre.extend(m);
            }
            vals.into_iter().flatten().collect()
        };
        let e = t.elapsed().as_secs_f64();
        if par && t32 {
            ph.regions += e; // combined parallel phase (gets + regions)
        } else {
            ph.get += e;
        }
        blk += e;
        // ---- B: MuHash (what a MuHash node does anyway)
        let t = Instant::now();
        let mut mh = kaspa_muhash::MuHash::new();
        let mut buf = Vec::with_capacity(128);
        for (k, v) in ins.iter().zip(&vals) {
            buf.clear();
            buf.extend_from_slice(k);
            buf.extend_from_slice(&v[st.off..]);
            mh.remove_element(&buf);
        }
        for (k, tl) in outs.iter().zip(&out_tails) {
            buf.clear();
            buf.extend_from_slice(k);
            buf.extend_from_slice(tl);
            mh.add_element(&buf);
        }
        black_box(mh.finalize());
        let e = t.elapsed().as_secs_f64();
        ph.mu += e;
        blk += e;
        // ---- C: leaf hashes of new outputs (T32-only cost; needed for the hashed layout even in BASE)
        let t = Instant::now();
        let out_vals: Vec<Vec<u8>> = outs
            .iter()
            .zip(&out_tails)
            .map(|(k, tl)| {
                if hashed {
                    let mut v = leaf_hash(k, tl).as_bytes().to_vec();
                    v.extend_from_slice(tl);
                    v
                } else {
                    tl.clone()
                }
            })
            .collect();
        let e = t.elapsed().as_secs_f64();
        if t32 {
            ph.lh += e;
            blk += e;
        }
        // ---- D: tree update
        let mut ov: Overlay = BTreeMap::new();
        if let Some(tr) = tree.as_mut() {
            let t = Instant::now();
            let mut ch: Vec<(Key, i8)> = Vec::with_capacity(ins.len() + outs.len());
            for k in &ins {
                ov.insert(*k, None);
                ch.push((*k, -1));
            }
            for (k, v) in outs.iter().zip(&out_vals) {
                ov.insert(*k, Some(v.clone()));
                ch.push((*k, 1));
            }
            ch.sort_unstable_by(|x, y| x.0.cmp(&y.0));
            let mut rd = Reader::new(&st);
            if par {
                rd.pre = Some(&pre);
            }
            let mut b2 = Vec::with_capacity(64);
            let root = tr.root;
            tr.root = upd(&mut tr.a, &mut rd, &ov, root, &[0u8; 36], 0, &ch, &mut b2);
            let e = t.elapsed().as_secs_f64();
            ph.tree += e;
            blk += e;
        }
        // ---- E: write batch
        let t = Instant::now();
        let mut batch = WriteBatch::default();
        for k in &ins {
            batch.delete(k);
        }
        for (k, v) in outs.iter().zip(out_vals) {
            batch.put(k, v);
        }
        db.write(batch).unwrap();
        let e = t.elapsed().as_secs_f64();
        ph.write += e;
        blk += e;
        bt.push(blk);
        nchg += (ins.len() + outs.len()) as u64;
        ntx += tx;
        blocks += 1;
    }
    let wall = start.elapsed().as_secs_f64();
    let c1 = ctr();
    let rb = proc_read_bytes() - r0;
    let tot: f64 = bt.iter().sum();
    let u = |x: f64| x * 1e6 / nchg as f64;
    let (p50, p99, mx) = (pct(&mut bt, 0.5) * 1e3, pct(&mut bt, 0.99) * 1e3, pct(&mut bt, 1.0) * 1e3);
    println!(
        "E1 [{label}] mode={} pre={} shape={} B~{target} S={s} layout={} leafcache={cache}: blocks={blocks} chg={nchg} tx={ntx} wall={wall:.0}s | {:.2} us/chg {:.2} us/tx => {:.0} chg/s | phases us/chg: get {:.2} par(get+regions) {:.2} muhash {:.2} leafH {:.2} tree {:.2} write {:.2} | blk ms p50 {p50:.2} p99 {p99:.2} max {mx:.2} | disk read {:.0} B/chg | /chg branchH {:.1} rows {:.1} fallback-seeks {:.2}",
        if t32 { "T32" } else { "BASE" },
        if par { "par8" } else { "seq" },
        if cons { "cons50" } else { "std" },
        if hashed { "h" } else { "p" },
        u(tot),
        tot * 1e6 / ntx as f64,
        nchg as f64 / tot,
        u(ph.get),
        u(ph.regions),
        u(ph.mu),
        u(ph.lh),
        u(ph.tree),
        u(ph.write),
        rb as f64 / nchg as f64,
        (c1.bh - c0.bh) as f64 / nchg as f64,
        (c1.reads - c0.reads) as f64 / nchg as f64,
        (c1.seeks - c0.seeks) as f64 / nchg as f64,
    );
    if let Some(tr) = &tree {
        match std::env::var("VERIFY").as_deref() {
            Ok("1") => {
                assert_eq!(tr.tree_root(), rebuild(&st, s, 8).tree_root(), "verify(rebuild) failed");
                println!("  verify vs 8-thread rebuild OK");
            }
            Ok("2") => {
                assert_eq!(tr.tree_root(), reference_from_db_off(&db, st.off), "verify(reference) failed");
                println!("  verify vs root_from_sorted_entries OK");
            }
            _ => {}
        }
    }
    live.save(&state_path(&dir));
    println!("  maxrss {:.0} MB", maxrss_kb() as f64 / 1024.0);
}

pub fn maxrss_kb() -> u64 {
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    ru.ru_maxrss as u64
}

fn rebuild_cmd(a: &[String]) {
    let dir = PathBuf::from(&a[3]);
    let th: usize = a[4].parse().unwrap();
    let hashed = a[5] == "h";
    let cache = hashed && a[6] == "1";
    let s: u64 = a[7].parse().unwrap();
    let db = Arc::new(DB::open(&db_options(), &dir).unwrap());
    let st = Store { db: db.clone(), cache, off: if hashed { 32 } else { 0 } };
    evict(&dir);
    let r0 = proc_read_bytes();
    let t = Instant::now();
    let tr = rebuild(&st, s, th);
    let el = t.elapsed().as_secs_f64();
    let rb = proc_read_bytes() - r0;
    let unary = unary(&tr);
    println!(
        "E2 [{}] REBUILD threads={th} layout={} leafcache={cache} S={s}: {el:.1}s, records={}, {:.0} ns/rec, disk read {:.0} MB ({:.0} MB/s), nodes={} unary={} ({:.2}*N/S) node {}B => {:.0} MB, arena cap {:.0} MB, maxrss {:.0} MB",
        a[2],
        if hashed { "h" } else { "p" },
        tr.a.count(tr.root),
        el * 1e9 / tr.a.count(tr.root) as f64,
        rb as f64 / 1e6,
        rb as f64 / 1e6 / el,
        tr.a.live(),
        unary,
        tr.a.live() as f64 * s as f64 / tr.a.count(tr.root) as f64,
        size_of::<Node>(),
        (tr.a.live() * size_of::<Node>()) as f64 / 1e6,
        (tr.a.nodes.capacity() * size_of::<Node>()) as f64 / 1e6,
        maxrss_kb() as f64 / 1024.0
    );
}

fn hash_cmd() {
    use sha2::Digest;
    let leaf = [7u8; 95];
    let br = [9u8; 66];
    let n = 3_000_000;
    let keyed_leaf = time_it(n, |i| {
        let mut h = QaspaUtxoLeafT32Hash::new();
        h.update(&leaf[..87]).update(i.to_le_bytes());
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
    let u_base = blake2b_simd::Params::new().hash_length(32).to_state();
    let pref_leaf = time_it(n, |i| {
        let mut h = u_base.clone();
        h.update(b"QaspaUtxoLeafT32").update(&leaf[..87]).update(&i.to_le_bytes());
        black_box(h.finalize());
    });
    let pref_br = time_it(n, |i| {
        let mut h = u_base.clone();
        h.update(b"QaspaUtxoBrT32V1").update(&br[..58]).update(&i.to_le_bytes());
        black_box(h.finalize());
    });
    let sha_leaf = time_it(n, |i| {
        let mut h = sha2::Sha256::new();
        h.update(b"QaspaUtxoLeafT32");
        h.update(&leaf[..87]);
        h.update(i.to_le_bytes());
        black_box(h.finalize());
    });
    let sha_br = time_it(n, |i| {
        let mut h = sha2::Sha256::new();
        h.update(b"QaspaUtxoBrT32V1");
        h.update(&br[..58]);
        h.update(i.to_le_bytes());
        black_box(h.finalize());
    });
    let shani = has_shani();
    println!(
        "E4 HASH ns/hash (leaf 95B / branch 66B): keyed-blake2b {keyed_leaf:.0} / {keyed_br:.0} | personal-blake2b {pers_leaf:.0} / {pers_br:.0} | prefix16-unkeyed-blake2b (111B/82B msg) {pref_leaf:.0} / {pref_br:.0} | sha256 prefix16 (111B/82B msg, cpu sha_ni={shani}) {sha_leaf:.0} / {sha_br:.0}"
    );
}

pub fn main(a: &[String]) {
    match a[2].as_str() {
        "load" => load_cmd(Path::new(&a[3]), a[4].parse().unwrap(), a[5] == "h"),
        "hash" => hash_cmd(),
        _ => match a[3].as_str() {
            "rebuild" => {
                let mut b = a.to_vec();
                b.remove(3);
                rebuild_cmd(&b)
            }
            _ => run_cmd(a),
        },
    }
}

#[cfg(target_arch = "x86_64")]
fn has_shani() -> bool {
    std::arch::is_x86_feature_detected!("sha")
}
#[cfg(not(target_arch = "x86_64"))]
fn has_shani() -> bool {
    false
}
