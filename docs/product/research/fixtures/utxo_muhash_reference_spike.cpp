// Research-only reference of the inherited MuHash arithmetic, not the optimized Rust implementation.
// Reuse the prior fixture's record generator, queue and trie in the same process.
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wreturn-type"
#define main previous_fixture_main
#include "utxo_native_spike.cpp"
#undef main
#pragma GCC diagnostic pop
#include <openssl/bn.h>
#include <openssl/crypto.h>
#include <numeric>
#include <sstream>
extern "C" int crypto_stream_chacha20(unsigned char*, unsigned long long, const unsigned char*, const unsigned char*);
using B = std::unique_ptr<BIGNUM, decltype(&BN_free)>;
using Ctx = std::unique_ptr<BN_CTX, decltype(&BN_CTX_free)>;
static B bn(){ B r(BN_new(),BN_free); assert(r); return r; }
static S keyed(const S& data,const S& domain){ S out(32,'\0');assert(crypto_generichash((unsigned char*)out.data(),32,(const unsigned char*)data.data(),data.size(),(const unsigned char*)domain.data(),domain.size())==0);return out; }
struct Mu {
 B p=bn(),num=bn(),den=bn(),e=bn(); Ctx ctx{BN_CTX_new(),BN_CTX_free};
 Mu(){assert(ctx && BN_set_bit(p.get(),3072) && BN_sub_word(p.get(),1103717) && BN_one(num.get()) && BN_one(den.get()));}
 void op(const S& r,bool add){auto seed=keyed(r,"MuHashElement");unsigned char out[384],nonce[8]={};assert(crypto_stream_chacha20(out,sizeof(out),nonce,(const unsigned char*)seed.data())==0);assert(BN_lebin2bn(out,sizeof(out),e.get()));auto x=add?num.get():den.get();assert(BN_mod_mul(x,x,e.get(),p.get(),ctx.get()));}
 S root(){if(!BN_is_one(den.get())){assert(BN_mod_inverse(e.get(),den.get(),p.get(),ctx.get()));assert(BN_mod_mul(num.get(),num.get(),e.get(),p.get(),ctx.get())&&BN_one(den.get()));}unsigned char bytes[384];assert(BN_bn2lebinpad(num.get(),bytes,sizeof(bytes))==384);return keyed(S((char*)bytes,sizeof(bytes)),"MuHashFinalize");}
};
static S unhex(const S& s){assert(s.size()%2==0);S r;for(size_t i=0;i<s.size();i+=2)r+=char(std::stoul(s.substr(i,2),nullptr,16));return r;}
static void vectors(){
 Mu total;assert(hex(total.root())=="544eb3142c000f0ad2c76ac41f4222abbababed830eeafee4b6dc56b52d5cac0");
 // Three upstream test-vector records and expected singleton/cumulative digests.
 const S data[]={
 "982051fd1e4ba744bbbe680e1fee14677ba1a3c3540bf7b1cdb606e857233e0e00000000010000000100f2052a0100000043410496b538e853519c726a2c91e61ec11600ae1390813a627c66fb8be7947be63c52da7589379515d4e0a604f8141781e62294721166bf621e73a82cbf2342c858eeac",
 "d5fdcc541e25de1c7a5addedf24858b8bb665c9f36ef744ee42c316022c90f9b00000000020000000100f2052a010000004341047211a824f55b505228e4c3d5194c1fcfaa15a456abdf37f9b9d97a4040afc073dee6c89064984f03385237d92167c13e236446b417ab79a0fcae412ae3316b77ac",
 "44f672226090d85db9a9f2fbfe5f0f9609b387af7be5b7fbb7a1767c831c9e9900000000030000000100f2052a0100000043410494b9d3e76c5b1629ecf97fff95d7a4bbdac87cc26099ada28066c6ff1eb9191223cd897194a08d0c2726c5747f1db49e8cf90e75dc3e3550ae9b30086f3cd5aaac"};
 const S single[]={"2c379620fdf4ec0ac253cbe4ba82c2bbdc0fedac7fe0e452957d93757bbff5c1","668bb292ef152c54db0f5714bf45ff8da7b1d41c0c5026ad655b2f9e1be67e21","f40b20bdc43ef2f01a173b767cb9c6b8db5602eb535fcb9827385f9b0e3afaf4"};
 const S cumulative[]={single[0],"b15bd1124a6b52e64eda3c3023c587e455a79e748c8c954dd7411d0dbd973863","e69c6e050410761648ce6276a81c8044b9efb1715ea6f6fb9f8cf7a8c1e80396"};
 V records;for(int i=0;i<3;i++){S h=data[i];h.erase(std::remove(h.begin(),h.end(),' '),h.end());auto r=unhex(h);records.push_back(r);Mu m;m.op(r,true);assert(hex(m.root())==single[i]);total.op(r,true);assert(hex(total.root())==cumulative[i]);}
 for(auto it=records.rbegin();it!=records.rend();++it)total.op(*it,false);
 assert(hex(total.root())=="544eb3142c000f0ad2c76ac41f4222abbababed830eeafee4b6dc56b52d5cac0");
 std::cout<<"vectors PASS\n";
}
static double elapsed(Clock::time_point s){return std::chrono::duration<double,std::milli>(Clock::now()-s).count();}
int main(int argc,char** argv){
 if(sodium_init()<0||(argc!=3&&argc!=4))return 2;
 #ifdef NDEBUG
 return 3;
 #endif
 vectors();U n=std::stoull(argv[1]),batch=std::stoull(argv[2]);int reps=argc==4?std::stoi(argv[3]):3;assert(n>=2048&&batch>0&&std::gcd(n,U(7919))==1&&reps>0);V initial;for(U i=0;i<n;i++)initial.push_back(rec(i));std::sort(initial.begin(),initial.end());
 for(int rep=0;rep<reps;rep++){
  auto start=Clock::now();Mu m;for(auto& r:initial)m.op(r,true);auto mr=m.root();double mb=elapsed(start);start=Clock::now();Trie t;P node=t.build(initial,0,initial.size());auto tr=t.root(node);double tb=elapsed(start);start=Clock::now();Queue q;q.apply({},initial);auto qr=q.root();double qb=elapsed(start);V expected=initial;double mm=0,mf=0,tm=0,qm=0;
  for(U i=0;i<2048;i+=batch){V rm,ad;for(U j=i;j<std::min(i+batch,U(2048));j++){U pos=(7919*j)%n;rm.push_back(initial[pos]);S a=rec(n+j);ad.push_back(a);expected[pos]=a;}std::sort(rm.begin(),rm.end());std::sort(ad.begin(),ad.end());
   // Rotate algorithm order between repetitions; time updates and one root per block.
   for(int k=0;k<3;k++){start=Clock::now();switch((k+rep)%3){case 0:for(auto& r:rm)m.op(r,false);for(auto& r:ad)m.op(r,true);mm+=elapsed(start);start=Clock::now();mr=m.root();mf+=elapsed(start);break;case 1:node=t.apply(node,rm,ad);tr=t.root(node);tm+=elapsed(start);break;case 2:q.apply(rm,ad);qr=q.root();qm+=elapsed(start);break;}}
  }
  // Rebuild from identical final records, in reverse order for the commutative baseline.
  Mu oracle;for(auto it=expected.rbegin();it!=expected.rend();++it)oracle.op(*it,true);assert(oracle.root()==mr);std::sort(expected.begin(),expected.end());assert(t.root(t.build(expected,0,expected.size()))==tr);q.verify(expected);
  std::cout<<std::setprecision(9)<<n<<' '<<batch<<' '<<rep<<' '<<mb<<' '<<tb<<' '<<qb<<' '<<mm<<' '<<mf<<' '<<tm<<' '<<qm<<" PASS\n";
 }
}
