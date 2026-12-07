//! Research-only RocksDB layout comparison. Uses the same candidate algorithms as the prior CPU spike.
//! One authoritative UTXO map; every mutation/root/journal in one WAL-enabled WriteBatch.
use super::*;
use kaspa_database::prelude::{ConnBuilder, DB};
use kaspa_hashes::{Hasher, MuHashFinalizeHash};
use rocksdb::{Direction, IteratorMode, WriteBatch, WriteOptions};
use std::{collections::BTreeMap, io::Read, path::Path, process::Command, sync::Arc};

const BATCH: usize = 32;
const BLOCKS: usize = PAIRS / BATCH;
const RECORDS_PER_DIFF: usize = 2 * BATCH * RECORD;
type Live<'a> = BTreeMap<K, &'a [u8]>;

fn db_open(path: &Path) -> Arc<DB> {
    ConnBuilder::default().with_db_path(path.to_owned()).with_files_limit(64).build().unwrap()
}
fn prefixed(prefix: u8, key: &[u8]) -> Vec<u8> {
    let mut k = vec![prefix]; k.extend_from_slice(key); k
}
fn indexed(prefix: u8, i: u64) -> Vec<u8> { prefixed(prefix, &i.to_be_bytes()) }
fn event_bytes(e: Event) -> [u8;49] {
    let mut v = [0;49]; v[0]=e.op; v[1..].copy_from_slice(&e.digest); v
}
fn event(v: &[u8]) -> Event {
    assert_eq!(v.len(),49); assert!(v[0]<=1);
    Event{op:v[0],digest:v[1..].try_into().unwrap()}
}
fn read_u64(v: &[u8]) -> u64 { u64::from_be_bytes(v.try_into().unwrap()) }
fn get(db: &DB, k: &[u8]) -> Vec<u8> { db.get(k).unwrap().expect("missing persisted key") }

#[derive(Default)]
struct Writes { batch: WriteBatch, bytes: u64, puts: u64, deletes: u64 }
impl Writes {
    fn put(&mut self,k: &[u8],v: &[u8]) {
        self.bytes+=(k.len()+v.len()) as u64; self.puts+=1; self.batch.put(k,v);
    }
    fn del(&mut self,k: &[u8]) {
        self.bytes+=k.len() as u64; self.deletes+=1; self.batch.delete(k);
    }
    fn commit(self, db:&DB, sync:bool, cut:Option<&str>) -> (u64,u64,u64) {
        if cut==Some("before") { std::process::exit(77); }
        let mut options=WriteOptions::default(); options.set_sync(sync);
        db.write_opt(self.batch,&options).unwrap();
        if cut==Some("after") { std::process::exit(77); }
        (self.bytes,self.puts,self.deletes)
    }
}

// Content-addressed Patricia nodes: only fresh paths traversed/written, old nodes retained.
// A rollback to an existing root needs no new node writes; no GC is modeled.
fn persist_tree(tree:&mut Tree<'_>, mut writes:Option<&mut Writes>) {
    let Some(n)=tree.as_mut() else { return };
    persist_node(n, writes.as_deref_mut());
}
fn persist_node(n:&mut Node<'_>, mut writes:Option<&mut Writes>) {
    if n.persisted { return; }
    let mut value=Vec::new();
    match &mut n.kind {
        Kind::Leaf=>{ value.push(1); value.extend_from_slice(n.repr); }
        Kind::Branch{pos,left,right}=>{
            persist_node(left,writes.as_deref_mut());
            persist_node(right,writes.as_deref_mut());
            value.push(2); value.extend_from_slice(&(*pos as u16).to_be_bytes());
            value.extend_from_slice(&left.digest); value.extend_from_slice(&right.digest);
        }
    }
    if let Some(w)=writes { w.put(&prefixed(b't',&n.digest),&value); }
    n.persisted=true;
}
fn load_node<'a>(db:&DB,d:D,live:&Live<'a>,count:&mut usize,depth:usize)->Box<Node<'a>> {
    assert!(depth<=288);
    let v=get(db,&prefixed(b't',&d));
    let mut n=match v[0] {
        1=>{
            assert_eq!(v.len(),1+RECORD); let r=*live.get(&key(&v[1..])).unwrap();
            assert_eq!(r,&v[1..]); *count+=1; leaf(r)
        }
        2=>{
            assert_eq!(v.len(),99); let pos=u16::from_be_bytes(v[1..3].try_into().unwrap()) as usize;
            assert!(pos<288);
            let left=load_node(db,v[3..51].try_into().unwrap(),live,count,depth+1);
            let right=load_node(db,v[51..99].try_into().unwrap(),live,count,depth+1);
            assert_eq!(split(left.repr,right.repr),pos); branch(pos,left,right)
        }
        _=>panic!("node tag")
    };
    assert_eq!(n.digest,d); n.persisted=true; n
}
fn verify_tree<'a>(n:&Node<'_>, expected:&mut impl Iterator<Item=&'a [u8]>) {
    match &n.kind {
        Kind::Leaf=>assert_eq!(n.repr,expected.next().unwrap()),
        Kind::Branch{left,right,..}=>{verify_tree(left,expected);verify_tree(right,expected);}
    }
}

enum State<'a> { Mu(MuHash), Queue(Queue,u64), Trie(Tree<'a>) }
impl<'a> State<'a> {
    fn new(alg:&str)->Self {
        match alg {"mu"=>Self::Mu(MuHash::new()),"queue"=>Self::Queue(Queue::new(),0),
                   "trie"=>Self::Trie(None),_=>panic!("algorithm")}
    }
    fn meta(&mut self)->Vec<u8> {
        match self {
            Self::Mu(m)=>{
                let s=m.serialize(); let mut v=MuHashFinalizeHash::hash(s).as_bytes().to_vec();
                v.extend_from_slice(&s); v
            }
            Self::Queue(q,start)=>{
                let mut v=q.root().to_vec(); v.extend_from_slice(&q.head); v.extend_from_slice(&q.tail);
                v.extend_from_slice(&start.to_be_bytes()); v.extend_from_slice(&(q.events.len() as u64).to_be_bytes()); v
            }
            Self::Trie(t)=>{
                let mut v=trie_root(t,&h(b"empty",&[])).to_vec();
                if let Some(n)=t { v.extend_from_slice(&n.digest); } v
            }
        }
    }
    fn init(&mut self,initial:&[&'a [u8]],w:&mut Writes) {
        match self {
            Self::Mu(m)=>for r in initial {m.add_element(r);},
            Self::Queue(q,start)=>{
                assert_eq!(*start,0); q.apply(&[],initial);
                for (i,&e) in q.events.iter().enumerate(){w.put(&indexed(b'q',i as u64),&event_bytes(e));}
            }
            Self::Trie(t)=>{*t=build(initial);persist_tree(t,Some(w));}
        }
    }
    fn forward(&mut self,rm:&[&[u8]],ad:&[&'a [u8]],w:&mut Writes)->Vec<u8> {
        match self {
            Self::Mu(m)=>{for r in rm{m.remove_element(r);}for r in ad{m.add_element(r);}Vec::new()}
            Self::Trie(t)=>{*t=trie_apply(t.take(),rm,ad);persist_tree(t,Some(w));Vec::new()}
            Self::Queue(q,start)=>{
                let old_end=*start+q.events.len() as u64; let mut end=old_end;
                let mut popped=Vec::new();
                q.apply_observed(rm,ad,|append,e|{
                    if append{w.put(&indexed(b'q',end),&event_bytes(e));end+=1;}
                    else{if *start<old_end{popped.extend_from_slice(&event_bytes(e));}
                         w.del(&indexed(b'q',*start));*start+=1;}
                });
                assert_eq!(end-*start,q.events.len() as u64);popped
            }
        }
    }
    fn undo(&mut self,rm:&[&'a [u8]],ad:&[&'a [u8]],parent:&[u8],extra:&[u8],w:&mut Writes) {
        match self {
            Self::Mu(m)=>{assert!(extra.is_empty());for r in ad{m.remove_element(r);}for r in rm{m.add_element(r);}}
            Self::Trie(t)=>{assert!(extra.is_empty());*t=trie_apply(t.take(),ad,rm);persist_tree(t,None);}
            Self::Queue(q,start)=>{
                let old_start=read_u64(&parent[128..136]);let old_end=old_start+read_u64(&parent[136..144]);
                let child_end=*start+q.events.len() as u64;
                assert!(old_start<=*start && old_end<=child_end);
                for i in (old_end.max(*start)..child_end).rev(){
                    q.events.pop_back().unwrap();w.del(&indexed(b'q',i));
                }
                let prefix=old_start..(*start).min(old_end);
                assert_eq!(extra.len(),usize::try_from(prefix.end-prefix.start).unwrap()*49);
                for (i,b) in prefix.rev().zip(extra.rchunks_exact(49)){
                    q.events.push_front(event(b));w.put(&indexed(b'q',i),b);
                }
                for r in ad{let d=q.live.remove(&key(r)).unwrap();assert!(q.digests.remove(&d));}
                for r in rm{let d=h(b"record",&[r]);assert!(q.live.insert(key(r),d).is_none());assert!(q.digests.insert(d));}
                *start=old_start;q.head=parent[32..80].try_into().unwrap();q.tail=parent[80..128].try_into().unwrap();
                assert_eq!(q.events.len() as u64,old_end-old_start);
            }
        }
        assert_eq!(self.meta(),parent);
    }
    fn reopen(alg:&str,db:&DB,live:&Live<'a>)->Self {
        let m=get(db,b"m"); let mut s=match alg {
            "mu"=>{
                let mut mu=MuHash::deserialize(m[32..].try_into().unwrap()).unwrap();
                let mut fresh=MuHash::new();for r in live.values(){fresh.add_element(r);}
                assert_eq!(mu.finalize(),fresh.finalize());Self::Mu(mu)
            }
            "queue"=>{
                assert_eq!(m.len(),144);let start=read_u64(&m[128..136]);let count=read_u64(&m[136..144]);
                let mut q=Queue::new();q.head=m[32..80].try_into().unwrap();q.tail=m[80..128].try_into().unwrap();
                for r in live.values(){let d=h(b"record",&[r]);assert!(q.live.insert(key(r),d).is_none());assert!(q.digests.insert(d));}
                for row in db.iterator(IteratorMode::From(b"q",Direction::Forward)){
                    let (k,v)=row.unwrap();if k[0]!=b'q'{break;}
                    assert_eq!(k.as_ref(),indexed(b'q',start+q.events.len() as u64).as_slice());q.events.push_back(event(&v));
                }
                assert_eq!(q.events.len() as u64,count);q.verify(&live.values().copied().collect::<Vec<_>>());
                Self::Queue(q,start)
            }
            "trie"=>{
                let mut count=0;let t=if m.len()==32 {None}else{Some(load_node(db,m[32..].try_into().unwrap(),live,&mut count,0))};
                assert_eq!(count,live.len());let mut expected=live.values().copied();
                if let Some(n)=&t{verify_tree(n,&mut expected);}assert!(expected.next().is_none());
                Self::Trie(t)
            }
            _=>panic!("algorithm")
        };
        assert_eq!(s.meta(),m); check_map(db,live);s
    }
}

fn check_map(db:&DB,live:&Live<'_>) {
    let mut expected=live.iter();
    for row in db.iterator(IteratorMode::From(b"u",Direction::Forward)){
        let(k,v)=row.unwrap();if k[0]!=b'u'{break;}
        let (ek,ev)=expected.next().expect("extra persisted UTXO");
        assert_eq!(&k[1..],ek);assert_eq!(v.as_ref(),*ev);
    }
    assert!(expected.next().is_none(),"missing persisted UTXO");
}
fn change_live<'a>(live:&mut Live<'a>,rm:&[&[u8]],ad:&[&'a [u8]]) {
    for r in rm{assert_eq!(live.remove(&key(r)),Some(*r));}
    for &r in ad{assert!(live.insert(key(r),r).is_none());}
}
fn stage_map(w:&mut Writes,rm:&[&[u8]],ad:&[&[u8]]) {
    for r in rm{w.del(&prefixed(b'u',&key(r)));}for r in ad{w.put(&prefixed(b'u',&key(r)),r);}
}
fn initialize<'a>(alg:&str,db:&DB,initial:&[&'a [u8]],sync:bool)->State<'a>{
    let mut s=State::new(alg);let mut w=Writes::default();
    stage_map(&mut w,&[],initial);s.init(initial,&mut w);let m=s.meta();
    w.put(b"m",&m);w.put(&indexed(b'r',0),&m);w.put(b"h",&0u64.to_be_bytes());w.commit(db,sync,None);s
}
fn advance<'a>(s:&mut State<'a>,db:&DB,height:u64,rm:&[&[u8]],ad:&[&'a [u8]],sync:bool,cut:Option<&str>)->(u64,u64,u64){
    assert_eq!(rm.len(),BATCH);assert_eq!(ad.len(),BATCH);
    let mut w=Writes::default();stage_map(&mut w,rm,ad);let extra=s.forward(rm,ad,&mut w);
    let mut j=Vec::new();for r in rm.iter().chain(ad.iter()){j.extend_from_slice(r);}j.extend_from_slice(&extra);
    let m=s.meta();w.put(&indexed(b'j',height),&j);w.put(&indexed(b'r',height),&m);w.put(b"m",&m);
    w.put(b"h",&height.to_be_bytes());w.commit(db,sync,cut)
}
fn rollback<'a>(s:&mut State<'a>,db:&DB,height:u64,rm:&[&'a [u8]],ad:&[&'a [u8]],sync:bool){
    let j=get(db,&indexed(b'j',height));assert!(j.len()>=RECORDS_PER_DIFF);
    // Exact original records read from the persisted journal, compared with the independent workload.
    for (a,b) in j[..RECORDS_PER_DIFF].chunks_exact(RECORD).zip(rm.iter().chain(ad.iter())){assert_eq!(a,*b);}
    let parent=get(db,&indexed(b'r',height-1));let mut w=Writes::default();stage_map(&mut w,ad,rm);
    s.undo(rm,ad,&parent,&j[RECORDS_PER_DIFF..],&mut w);
    w.del(&indexed(b'j',height));w.del(&indexed(b'r',height));w.put(b"m",&parent);w.put(b"h",&(height-1).to_be_bytes());w.commit(db,sync,None);
}
fn workload(data:&[u8],n:usize)->(Vec<&[u8]>,Vec<(Vec<&[u8]>,Vec<&[u8]>)>){
    let rows:Vec<_>=data.chunks_exact(RECORD).collect();assert_eq!(rows.len(),n+PAIRS);
    let mut initial=rows[..n].to_vec();initial.sort_unstable();
    let blocks=(0..BLOCKS).map(|b|{
        let mut rm=Vec::new();let mut ad=Vec::new();
        for j in b*BATCH..(b+1)*BATCH{rm.push(initial[(7919*j)%n]);ad.push(rows[n+j]);}
        rm.sort_unstable();ad.sort_unstable();(rm,ad)
    }).collect();(initial,blocks)
}
fn read_data(n:usize)->Vec<u8>{
    let mut data=vec![0;(n+PAIRS)*RECORD];
    fs::File::open(std::env::var_os("RQ01_DATA").unwrap()).unwrap().read_exact(&mut data).unwrap();data
}
fn env_args()->(String,usize,bool){
    (std::env::var("RQ01_ALG").unwrap(),std::env::var("RQ01_N").unwrap().parse().unwrap(),
     std::env::var("RQ01_SYNC").unwrap()=="1")
}
fn total_bytes(path:&Path)->u64 {
    fs::read_dir(path).unwrap().map(|e|{let e=e.unwrap();let m=e.metadata().unwrap();if m.is_dir(){total_bytes(&e.path())}else{m.len()}}).sum()
}
fn rss_kib()->u64{
    fs::read_to_string("/proc/self/status").unwrap().lines().find_map(|s|s.strip_prefix("VmHWM:"))
        .unwrap().split_whitespace().next().unwrap().parse().unwrap()
}
#[test]
#[ignore="isolated process exit control"]
fn rq01_storage_child(){
    let(alg,n,sync)=env_args();let data=read_data(n);let(initial,blocks)=workload(&data,n);
    let live=initial.iter().map(|&r|(key(r),r)).collect();let db=db_open(Path::new(&std::env::var("RQ01_DB_PATH").unwrap()));
    let mut s=State::reopen(&alg,&db,&live);assert_eq!(read_u64(&get(&db,b"h")),0);
    let(rm,ad)=&blocks[0];let cut=std::env::var("RQ01_CUT").unwrap();advance(&mut s,&db,1,rm,ad,sync,Some(&cut));
    panic!("missing process exit");
}
#[test]
#[ignore="isolated real RocksDB comparison, not a required check"]
fn rq01_storage(){
    let(alg,n,sync)=env_args();let data=read_data(n);let(initial,blocks)=workload(&data,n);
    let mut live:Live<'_>=initial.iter().map(|&r|(key(r),r)).collect();assert_eq!(live.len(),n);
    let temp=tempfile::tempdir().unwrap();let path=temp.path().join("db");
    let mut db=db_open(&path);let begin=Instant::now();let mut s=initialize(&alg,&db,&initial,sync);let build_ms=begin.elapsed().as_secs_f64()*1000.;
    let genesis=s.meta();let mut crash=0;
    if n==10_000 {
        for cut in ["before","after"]{
            drop(s);drop(db);
            let status=Command::new(std::env::current_exe().unwrap())
                .args(["--ignored","--exact","rq01_storage::rq01_storage_child","--nocapture"])
                .env("RQ01_DB_PATH",&path).env("RQ01_CUT",cut).status().unwrap();
            assert_eq!(status.code(),Some(77));db=db_open(&path);
            let(rm,ad)=&blocks[0];let after=cut=="after";
            if after{change_live(&mut live,rm,ad);}
            assert_eq!(read_u64(&get(&db,b"h")),u64::from(after));s=State::reopen(&alg,&db,&live);
            if after{rollback(&mut s,&db,1,rm,ad,sync);change_live(&mut live,ad,rm);}
            else{assert!(db.get(indexed(b'j',1)).unwrap().is_none());assert!(db.get(indexed(b'r',1)).unwrap().is_none());}
            assert_eq!(s.meta(),genesis);check_map(&db,&live);crash+=1;
        }
    }
    let mut samples=Vec::new();let(mut bytes,mut puts,mut deletes)=(0,0,0);
    for (i,(rm,ad)) in blocks.iter().enumerate(){
        let t=Instant::now();let (b,p,d)=advance(&mut s,&db,(i+1) as u64,rm,ad,sync,None);
        samples.push(t.elapsed().as_secs_f64()*1000.);bytes+=b;puts+=p;deletes+=d;change_live(&mut live,rm,ad);
    }
    let original=s.meta();check_map(&db,&live);
    let compact=Instant::now();drop(s);db.flush().unwrap();db.compact_range(None::<&[u8]>,None::<&[u8]>);drop(db);
    let compact_ms=compact.elapsed().as_secs_f64()*1000.;let disk_bytes=total_bytes(&path);
    let reopen=Instant::now();db=db_open(&path);s=State::reopen(&alg,&db,&live);assert_eq!(s.meta(),original);
    let reopen_ms=reopen.elapsed().as_secs_f64()*1000.;
    let mut rollback_ms=0.;
    for i in (BLOCKS-16..BLOCKS).rev(){
        let(rm,ad)=&blocks[i];let t=Instant::now();rollback(&mut s,&db,(i+1) as u64,rm,ad,sync);
        rollback_ms+=t.elapsed().as_secs_f64()*1000.;change_live(&mut live,ad,rm);
    }
    assert_eq!(read_u64(&get(&db,b"h")),(BLOCKS-16) as u64);
    drop(s);drop(db);db=db_open(&path);s=State::reopen(&alg,&db,&live);
    let parent=s.meta();
    // Replay a distinct order of disjoint blocks. Canonical roots must converge; queue may differ.
    for (i,(rm,ad)) in blocks[BLOCKS-16..].iter().rev().enumerate(){
        advance(&mut s,&db,(BLOCKS-16+i+1) as u64,rm,ad,sync,None);change_live(&mut live,rm,ad);
    }
    let alternate=s.meta();if alg!="queue"{assert_eq!(alternate,original);}
    drop(s);drop(db);db=db_open(&path);s=State::reopen(&alg,&db,&live);assert_eq!(s.meta(),alternate);
    for (i,(rm,ad)) in blocks[BLOCKS-16..].iter().enumerate(){
        rollback(&mut s,&db,(BLOCKS-i) as u64,rm,ad,sync);change_live(&mut live,ad,rm);
    }
    assert_eq!(s.meta(),parent);
    for (i,(rm,ad)) in blocks.iter().enumerate().skip(BLOCKS-16){
        advance(&mut s,&db,(i+1) as u64,rm,ad,sync,None);change_live(&mut live,rm,ad);
    }
    assert_eq!(s.meta(),original);
    drop(s);drop(db);db=db_open(&path);s=State::reopen(&alg,&db,&live);assert_eq!(s.meta(),original);
    let total:f64=samples.iter().sum();samples.sort_by(f64::total_cmp);let p99=samples[(99*samples.len()).div_ceil(100)-1];
    println!("RQ01_STORAGE alg={alg} n={n} sync={sync} blocks={BLOCKS} build_ms={build_ms:.3} hot_ms={total:.3} p99_ms={p99:.6} logical_bytes={bytes} puts={puts} deletes={deletes} disk_bytes={disk_bytes} compact_ms={compact_ms:.3} reopen_ms={reopen_ms:.3} rollback16_ms={rollback_ms:.3} rss_kib={} crashes={crash} alternate_diff={} replay=PASS",
             rss_kib(),alternate!=original);
}
