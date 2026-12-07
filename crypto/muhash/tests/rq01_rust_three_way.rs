//! Isolated research only: ephemeral same-language comparison, not consensus.
use kaspa_muhash::MuHash;
use std::{collections::{HashMap, HashSet, VecDeque}, fs, time::{Duration, Instant}};

const RECORD: usize = 95;
const PAIRS: usize = 2048;
type D = [u8;48];
type R = [u8;32];
type K = [u8;36];
fn h<const N: usize>(tag: &[u8], parts: &[&[u8]]) -> [u8;N] {
    let mut state = blake2b_simd::Params::new().hash_length(N).to_state();
    state.update(b"Qaspa/RQ01/trie-spike/v1/");
    state.update(tag);
    for part in parts { state.update(part); }
    state.finalize().as_bytes().try_into().unwrap()
}
fn key(r: &[u8]) -> K { r[..36].try_into().unwrap() }
fn hex(r: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(r.len()*2);
    for b in r { write!(&mut s, "{b:02x}").unwrap(); }
    s
}
#[derive(Clone, Copy)]
struct Event { op: u8, digest: D }
fn link(prev: &D, e: Event) -> D { h(b"link", &[prev, &[e.op], &e.digest]) }
struct Queue {
    head: D, tail: D, events: VecDeque<Event>,
    live: HashMap<K,D>, digests: HashSet<D>,
}
impl Queue {
    fn new() -> Self {
        let head = h(b"queue-init", &[]);
        Self { head, tail: head, events: VecDeque::new(), live: HashMap::new(), digests: HashSet::new() }
    }
    fn append(&mut self, e: Event) {
        self.tail = link(&self.tail,e);
        self.events.push_back(e);
    }
    fn apply(&mut self, rm: &[&[u8]], ad: &[&[u8]]) {
        self.apply_observed(rm, ad, |_, _| {});
    }
    fn apply_observed(&mut self, rm: &[&[u8]], ad: &[&[u8]], mut observe: impl FnMut(bool, Event)) {
        for &r in rm {
            let d = h(b"record", &[r]);
            assert_eq!(self.live.remove(&key(r)), Some(d));
            assert!(self.digests.remove(&d));
            let e = Event { op:0, digest:d }; observe(true, e); self.append(e);
            for _ in 0..self.events.len().min(6) {
                let e = self.events.pop_front().unwrap();
                observe(false, e); self.head = link(&self.head,e);
                if e.op == 1 && self.digests.contains(&e.digest) { observe(true, e); self.append(e); }
            }
        }
        for &r in ad {
            let d = h(b"record", &[r]);
            assert!(self.live.insert(key(r),d).is_none());
            assert!(self.digests.insert(d));
            let e = Event { op:1, digest:d }; observe(true, e); self.append(e);
        }
        assert!(self.events.len() <= 2*self.live.len()+2);
    }
    fn root(&self) -> R { h(b"queue-root", &[&self.head, &(self.events.len() as u64).to_be_bytes(), &self.tail]) }
    fn verify(&self, expected: &[&[u8]]) {
        let mut end = self.head;
        let mut last = HashMap::new();
        for &e in &self.events { end = link(&end,e); last.insert(e.digest,e.op); }
        assert_eq!(end,self.tail);
        let opened: HashSet<_> = last.into_iter().filter_map(|(d,op)| (op==1).then_some(d)).collect();
        assert_eq!(opened,self.digests);
        assert_eq!(self.live.len(),expected.len());
        assert_eq!(self.digests.len(),expected.len());
        for &r in expected {
            let d: D = h(b"record", &[r]);
            assert_eq!(self.live.get(&key(r)),Some(&d));
        }
    }
}
type Tree<'a> = Option<Box<Node<'a>>>;
struct Node<'a> { repr: &'a [u8], digest: D, kind: Kind<'a>, persisted: bool }
enum Kind<'a> { Leaf, Branch { pos: usize, left: Box<Node<'a>>, right: Box<Node<'a>> } }
fn bit(r: &[u8], pos: usize) -> bool { (r[pos/8] >> (7-pos%8)) & 1 != 0 }
fn split(a: &[u8], b: &[u8]) -> usize {
    for (i,(&x,&y)) in a[..36].iter().zip(&b[..36]).enumerate() {
        if x != y { return i*8 + (x^y).leading_zeros() as usize; }
    }
    288
}
impl Node<'_> {
    fn pos(&self) -> usize {
        match &self.kind { Kind::Leaf => 288, Kind::Branch{pos,..} => *pos }
    }
}
fn leaf(r: &[u8]) -> Box<Node<'_>> { Box::new(Node{repr:r,digest:h(b"leaf",&[r]),kind:Kind::Leaf,persisted:false}) }
fn branch<'a>(pos:usize,left:Box<Node<'a>>,right:Box<Node<'a>>) -> Box<Node<'a>> {
    assert!(left.pos()>pos && right.pos()>pos && !bit(left.repr,pos) && bit(right.repr,pos));
    let digest = h(b"branch",&[&((287-pos) as u16).to_be_bytes(),&left.digest,&right.digest]);
    Box::new(Node{repr:left.repr,digest,kind:Kind::Branch{pos,left,right},persisted:false})
}
fn put<'a>(tree:Tree<'a>,item:Box<Node<'a>>) -> Box<Node<'a>> {
    let Some(node)=tree else { return item };
    let pos=split(node.repr,item.repr);
    if pos<node.pos() {
        return if bit(item.repr,pos) { branch(pos,node,item) } else { branch(pos,item,node) };
    }
    match node.kind {
        Kind::Leaf => panic!("duplicate key"),
        Kind::Branch{pos,left,right} => {
            if bit(item.repr,pos) { branch(pos,left,put(Some(right),item)) }
            else { branch(pos,put(Some(left),item),right) }
        }
    }
}
fn remove<'a>(node:Box<Node<'a>>,r:&[u8]) -> Tree<'a> {
    match node.kind {
        Kind::Leaf => { assert_eq!(node.repr,r); None }
        Kind::Branch{pos,left,right} => {
            if bit(r,pos) {
                Some(match remove(right,r) { Some(c)=>branch(pos,left,c), None=>left })
            } else {
                Some(match remove(left,r) { Some(c)=>branch(pos,c,right), None=>right })
            }
        }
    }
}
fn build<'a>(sorted:&[&'a [u8]]) -> Tree<'a> {
    match sorted.len() {
        0=>None,
        1=>Some(leaf(sorted[0])),
        n=>{
            let pos=split(sorted[0],sorted[n-1]);
            assert!(pos<288);
            let mid=sorted.partition_point(|r| !bit(r,pos));
            assert!(mid>0 && mid<n);
            Some(branch(pos,build(&sorted[..mid]).unwrap(),build(&sorted[mid..]).unwrap()))
        }
    }
}
fn trie_root(tree:&Tree<'_>,empty:&D)->R { h(b"trie-root",&[tree.as_ref().map_or(empty,|n| &n.digest)]) }
fn trie_apply<'a>(mut tree:Tree<'a>,rm:&[&[u8]],ad:&[&'a [u8]])->Tree<'a> {
    for r in rm { tree=remove(tree.take().unwrap(),r); }
    for &r in ad { tree=Some(put(tree,leaf(r))); }
    tree
}
const R10K:&str="edebc9e69715bff5bd381bcb191b75c3c557ba6dcc89b6fe69dd82e172468fd5";
const R200K:&str="fdbcb6f62d832f0715fe09c9141d49bf732dc43657e761968f48b9472df7156a";
#[test]
#[ignore = "isolated research only"]
fn rq01_rust_three_way() {
    let data=fs::read(std::env::var_os("RQ01_DATA").expect("generated RQ01_DATA")).unwrap();
    assert_eq!(data.len(),(1_000_000+PAIRS)*RECORD);
    let records:Vec<_>=data.chunks_exact(RECORD).collect();
    let empty=h(b"empty",&[]);
    let mut rows=0;
    for (n,batch,reps) in [(10_000,1,3),(10_000,32,3),(200_000,32,3),(200_000,128,3),(1_000_000,32,1)] {
        let mut initial=records[..n].to_vec(); initial.sort_unstable();
        for rep in 0..reps {
            let mut mu=MuHash::new(); let mut q=Queue::new(); let mut t=None;
            let mut mr=mu.finalize(); let mut qr=q.root(); let mut tr=trie_root(&t,&empty);
            let mut builds=[Duration::ZERO;3]; let mut hot=[Duration::ZERO;3];
            let mut samples=[Vec::new(),Vec::new(),Vec::new()];
            for k in 0..3 {
                let alg=(k+rep)%3; let start=Instant::now();
                match alg {
                    0=>{for r in &initial { mu.add_element(r); } mr=mu.finalize();}
                    1=>{q.apply(&[],&initial); qr=q.root();}
                    2=>{t=build(&initial); tr=trie_root(&t,&empty);}
                    _=>unreachable!()
                }
                builds[alg]=start.elapsed();
            }
            let cross=n==10_000 && batch==32 && rep==0;
            if cross { println!("RQ01_ROOT initial {} {}",hex(&tr),hex(&qr)); }
            let mut expected=initial.clone();
            for offset in (0..PAIRS).step_by(batch) {
                let mut rm=Vec::with_capacity(batch); let mut ad=Vec::with_capacity(batch);
                for j in offset..(offset+batch).min(PAIRS) {
                    let pos=(7919*j)%n; rm.push(initial[pos]); let new=records[n+j]; ad.push(new); expected[pos]=new;
                }
                rm.sort_unstable(); ad.sort_unstable();
                for k in 0..3 {
                    let alg=(k+rep)%3; let start=Instant::now();
                    match alg {
                        0=>{for r in &rm {mu.remove_element(r);} for r in &ad {mu.add_element(r);} mr=mu.finalize();}
                        1=>{q.apply(&rm,&ad); qr=q.root();}
                        2=>{t=trie_apply(t.take(),&rm,&ad); tr=trie_root(&t,&empty);}
                        _=>unreachable!()
                    }
                    let elapsed=start.elapsed(); hot[alg]+=elapsed; samples[alg].push(elapsed.as_nanos());
                }
                if cross { println!("RQ01_ROOT block {offset} {} {}",hex(&tr),hex(&qr)); }
            }
            let mut oracle=MuHash::new(); for r in expected.iter().rev() { oracle.add_element(r); }
            assert_eq!(mr,oracle.finalize());
            if n==10_000 {assert_eq!(mr.to_string(),R10K);}
            if n==200_000 {assert_eq!(mr.to_string(),R200K);}
            q.verify(&expected); expected.sort_unstable();
            assert_eq!(tr,trie_root(&build(&expected),&empty)); assert_eq!(qr,q.root());
            let mut p99=[0.0;3];
            for i in 0..3 {
                samples[i].sort_unstable(); let rank=(99*samples[i].len()).div_ceil(100)-1;
                p99[i]=samples[i][rank] as f64/1_000_000.0;
            }
            println!("RQ01_RUST3 n={n} batch={batch} rep={rep} mu_build_ms={:.3} queue_build_ms={:.3} trie_build_ms={:.3} mu_ms={:.3} queue_ms={:.3} trie_ms={:.3} mu_p99_ms={:.6} queue_p99_ms={:.6} trie_p99_ms={:.6} PASS",
                builds[0].as_secs_f64()*1000.0,builds[1].as_secs_f64()*1000.0,builds[2].as_secs_f64()*1000.0,
                hot[0].as_secs_f64()*1000.0,hot[1].as_secs_f64()*1000.0,hot[2].as_secs_f64()*1000.0,p99[0],p99[1],p99[2]);
            rows+=1;
        }
    }
    assert_eq!(rows,13); println!("RQ01_RUST3 COMPLETE rows={rows}");
}

#[path = "support/rq01_storage.rs"]
mod rq01_storage;
