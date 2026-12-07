// Research-only independent C++17 implementation of the Python RQ01 fixture.
// No consensus, network, persistence, MuHash comparison or production claims.
#include <algorithm>
#include <cassert>
#include <chrono>
#include <cstdint>
#include <deque>
#include <iomanip>
#include <iostream>
#include <memory>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <vector>
extern "C" int sodium_init();
extern "C" int crypto_generichash(unsigned char*, size_t, const unsigned char*, unsigned long long, const unsigned char*, size_t);
using S=std::string; using V=std::vector<S>; using U=uint64_t;
using Clock=std::chrono::steady_clock;
static S le(U x,int n){ S s; for(int i=0;i<n;i++) s+=char(x>>(8*i)); return s; }
static S be(U x,int n){ auto s=le(x,n); std::reverse(s.begin(),s.end()); return s; }
static S hash(const S& p,int n=48){ S s(n,'\0'); if(crypto_generichash((unsigned char*)s.data(),n,(const unsigned char*)p.data(),p.size(),nullptr,0)) std::abort(); return s; }
static S hex(const S& s){ S r; const char* h="0123456789abcdef"; for(unsigned char c:s){r+=h[c>>4];r+=h[c&15];}return r; }
static S rec(U i){ S tx=hash(le(i,8),32),sc=hash("synthetic-script"+tx,32); return tx+le(i%65537,4)+le(i,8)+le(1000+i%100,8)+le(i%11==0,1)+le(1,2)+le(sc.size(),8)+sc; }
static S key(const S& r){return r.substr(0,36);}
struct Meter{ U calls=0,bytes=0; S h(const S& tag,const S& data,int n=48){S p="Qaspa/RQ01/trie-spike/v1/"+tag+data; ++calls;bytes+=p.size();return hash(p,n);} };
static int bit(const S& k,int p){ return ((unsigned char)k[p/8]>>(7-p%8))&1; }
static int split(const S& a,const S& b){for(int i=0;i<288;i++)if(bit(a,i)!=bit(b,i))return i;return 288;}
struct Node; using P=std::shared_ptr<const Node>;
struct Node{ S k,d,record; int pos; P l,r; };
struct Trie{
 Meter m; S empty=m.h("empty","");
 P leaf(const S& r){return std::make_shared<Node>(Node{key(r),m.h("leaf",r),r,288,{},{}});}
 P branch(int p,P l,P r){assert(l&&r&&l->pos>p&&r->pos>p&&!bit(l->k,p)&&bit(r->k,p));return std::make_shared<Node>(Node{l->k,m.h("branch",be(287-p,2)+l->d+r->d),"",p,l,r});}
 P put(P n,P a){if(!n)return a;int p=split(n->k,a->k);if(p<n->pos)return bit(a->k,p)?branch(p,n,a):branch(p,a,n);assert(n->pos<288);return bit(a->k,n->pos)?branch(n->pos,n->l,put(n->r,a)):branch(n->pos,put(n->l,a),n->r);}
 P remove(P n,const S& r){assert(n);if(n->pos==288){assert(n->record==r);return {};}if(bit(r,n->pos)){auto c=remove(n->r,r);return c?branch(n->pos,n->l,c):n->l;}auto c=remove(n->l,r);return c?branch(n->pos,c,n->r):n->r;}
 P build(const V& a,size_t lo,size_t hi){if(lo==hi)return {};if(hi-lo==1)return leaf(a[lo]);int p=split(a[lo],a[hi-1]);assert(p<288);size_t mid=lo;while(mid<hi&&!bit(a[mid],p))++mid;assert(mid>lo&&mid<hi);return branch(p,build(a,lo,mid),build(a,mid,hi));}
 P apply(P n,const V& rm,const V& ad){for(auto& r:rm)n=remove(n,r);for(auto& r:ad)n=put(n,leaf(r));return n;}
 S root(P n){return m.h("trie-root",n?n->d:empty,32);}
};
struct Queue{
 Meter m; S head=m.h("queue-init",""),tail=head; std::deque<S> events; std::unordered_map<S,S> live;std::unordered_set<S> digests;
 void append(const S& e){events.push_back(e);tail=m.h("link",tail+e);}
 void apply(const V& rm,const V& ad){for(auto& r:rm){auto d=m.h("record",r);assert(live.at(key(r))==d);live.erase(key(r));assert(digests.erase(d)==1);append(S(1,0)+d);size_t steps=std::min(size_t(6),events.size());for(size_t i=0;i<steps;i++){S e=events.front();events.pop_front();head=m.h("link",head+e);if(e[0]&&digests.count(e.substr(1)))append(e);}}for(auto& r:ad){auto d=m.h("record",r);assert(live.emplace(key(r),d).second);assert(digests.insert(d).second);append(S(1,1)+d);}assert(events.size()<=2*live.size()+2);}
 S root(){return m.h("queue-root",head+be(events.size(),8)+tail,32);}
 void verify(const V& a){S h=head;std::unordered_map<S,bool> last;for(auto& e:events){h=m.h("link",h+e);last[e.substr(1)]=e[0];}assert(h==tail&&live.size()==a.size()&&digests.size()==a.size());size_t count=0;for(auto& kv:last)if(kv.second){assert(digests.count(kv.first));++count;}assert(count==a.size());for(auto& r:a){auto d=m.h("record",r);assert(live.at(key(r))==d&&digests.count(d));}}
};
int main(int argc,char** argv){
 if(sodium_init()<0||argc!=4)return 2;
#ifdef NDEBUG
 return 3; // assertions are part of the fixture
#endif
 U n=std::stoull(argv[1]),batch=std::stoull(argv[2]),reps=std::stoull(argv[3]);assert(n>=2048&&batch>0&&reps>0);
 V initial;for(U i=0;i<n;i++)initial.push_back(rec(i));std::sort(initial.begin(),initial.end());
 std::cout<<"record0 "<<hex(rec(0))<<"\n";
 for(U rep=0;rep<reps;rep++){
  Trie t;Queue q;P node=t.build(initial,0,initial.size());q.apply({},initial);S tr=t.root(node),qr=q.root();t.m={};q.m={};double tm=0,qm=0;V expected=initial;
  std::cout<<"initial "<<rep<<" "<<hex(tr)<<" "<<hex(qr)<<"\n";
  for(U i=0;i<2048;i+=batch){V rm,ad;for(U j=i;j<std::min(i+batch,U(2048));j++){U pos=(7919*j)%n;rm.push_back(initial[pos]);S a=rec(n+j);ad.push_back(a);expected[pos]=a;}std::sort(rm.begin(),rm.end());std::sort(ad.begin(),ad.end());
   auto start=Clock::now();node=t.apply(node,rm,ad);tr=t.root(node);tm+=std::chrono::duration<double,std::milli>(Clock::now()-start).count();
   start=Clock::now();q.apply(rm,ad);qr=q.root();qm+=std::chrono::duration<double,std::milli>(Clock::now()-start).count();
   std::cout<<"block "<<rep<<" "<<i<<" "<<hex(tr)<<" "<<hex(qr)<<"\n";
  }
  std::cout<<"metrics "<<rep<<" "<<std::setprecision(9)<<tm<<" "<<qm<<" "<<t.m.calls<<" "<<q.m.calls<<" "<<t.m.bytes<<" "<<q.m.bytes<<"\n";
  std::sort(expected.begin(),expected.end());assert(t.root(t.build(expected,0,expected.size()))==tr);q.verify(expected);std::cout<<"oracle "<<rep<<" PASS\n";
 }
}
