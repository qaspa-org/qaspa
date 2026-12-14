/* Research-only. cc -O2 -Wall -Wextra pq_signature_native.c -lcrypto -o pq_signature_native
 * taskset -c 0 ./pq_signature_native > pq_signature_native_results.csv */
#define _POSIX_C_SOURCE 200809L
#include <openssl/evp.h>
#include <openssl/err.h>
#include <openssl/core_names.h>
#include <openssl/params.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#define NS 3
#define NV 90
#define M 512
static void require(int ok,const char *why){if(!ok){fprintf(stderr,"FAIL: %s\n",why);ERR_print_errors_fp(stderr);exit(1);}}
static double now(void){struct timespec t;require(clock_gettime(CLOCK_MONOTONIC,&t)==0,"clock");return t.tv_sec*1000.0+t.tv_nsec/1000000.0;}
static int cmp(const void *a,const void *b){double x=*(const double*)a,y=*(const double*)b;return (x>y)-(x<y);}
static OSSL_PARAM *params(OSSL_PARAM p[2],const char *c){p[0]=OSSL_PARAM_construct_octet_string(OSSL_SIGNATURE_PARAM_CONTEXT_STRING,(void*)c,strlen(c));p[1]=OSSL_PARAM_construct_end();return p;}
static void sign_msg(EVP_PKEY *k,unsigned char *s,size_t *sz,const unsigned char *msg,const char *c){
    EVP_MD_CTX *ctx=EVP_MD_CTX_new();OSSL_PARAM p[2];require(ctx!=NULL,"new sign context");
    require(EVP_DigestSignInit_ex(ctx,NULL,NULL,NULL,"provider=default",k,params(p,c))==1,"sign init");
    require(EVP_DigestSign(ctx,s,sz,msg,M)==1,"sign");EVP_MD_CTX_free(ctx);
}
static int verify_msg(EVP_PKEY *k,const unsigned char *s,size_t sz,const unsigned char *msg,const char *c){
    EVP_MD_CTX *ctx=EVP_MD_CTX_new();OSSL_PARAM p[2];require(ctx!=NULL,"new verify context");
    require(EVP_DigestVerifyInit_ex(ctx,NULL,NULL,NULL,"provider=default",k,params(p,c))==1,"verify init");
    int r=EVP_DigestVerify(ctx,s,sz,msg,M);EVP_MD_CTX_free(ctx);ERR_clear_error();return r;
}
int main(int argc,char **argv){
    const char *algs[]={"ML-DSA-44","ML-DSA-65","ML-DSA-87","SLH-DSA-SHA2-128s","SLH-DSA-SHAKE-128s","SLH-DSA-SHA2-192s","SLH-DSA-SHAKE-192s","SLH-DSA-SHA2-256s","SLH-DSA-SHAKE-256s","SLH-DSA-SHA2-192f","SLH-DSA-SHAKE-192f","SLH-DSA-SHA2-256f","SLH-DSA-SHAKE-256f"};
    const size_t sizes[]={2420,3309,4627,7856,7856,16224,16224,29792,29792,35664,35664,49856,49856};
    const size_t pks[]={1312,1952,2592,32,32,48,48,64,64,48,48,64,64};
    const char *context="Qaspa/Research/v1";
    fprintf(stderr,"%s; %d signatures and %d verifications per scheme; %d-byte messages\n",OpenSSL_version(OPENSSL_VERSION),NS,NV,M);
    puts("algorithm,pk_bytes,sig_bytes,keygen_ms,sign_median_ms,sign_min_ms,sign_max_ms,verify_median_ms,verify_p95_ms,verify_max_ms,negative_checks");
    for(size_t a=0;a<sizeof(algs)/sizeof(algs[0]);a++){
        if(argc>1&&strcmp(argv[1],algs[a])!=0)continue;
        double start=now();EVP_PKEY *k=EVP_PKEY_Q_keygen(NULL,"provider=default",algs[a]);double kg=now()-start;
        require(k!=NULL,"keygen");EVP_PKEY *other=EVP_PKEY_Q_keygen(NULL,"provider=default",algs[a]);require(other!=NULL,"wrong keygen");
        size_t pklen=0;require(EVP_PKEY_get_raw_public_key(k,NULL,&pklen)==1&&pklen==pks[a],"public key size");
        unsigned char msg[NS][M],*sig[NS];size_t len[NS];double st[NS],vt[NV];
        for(int i=0;i<NS;i++){
            for(int j=0;j<M;j++)msg[i][j]=(unsigned char)(i*73+j*17+(j>>2));
            len[i]=sizes[a];sig[i]=malloc(len[i]);require(sig[i]!=NULL,"alloc");
            start=now();sign_msg(k,sig[i],&len[i],msg[i],context);st[i]=now()-start;require(len[i]==sizes[a],"signature size");
            require(verify_msg(k,sig[i],len[i],msg[i],context)==1,"positive");
        }
        for(int i=0;i<NV;i++){int j=i%NS;start=now();int ok=verify_msg(k,sig[j],len[j],msg[j],context);vt[i]=now()-start;require(ok==1,"timed verification");}
        msg[0][0]^=1;require(verify_msg(k,sig[0],len[0],msg[0],context)!=1,"changed message");msg[0][0]^=1;
        sig[0][len[0]/2]^=1;require(verify_msg(k,sig[0],len[0],msg[0],context)!=1,"changed signature");sig[0][len[0]/2]^=1;
        require(verify_msg(k,sig[0],len[0]-1,msg[0],context)!=1,"truncated signature");
        require(verify_msg(k,sig[0],len[0],msg[0],"Qaspa/Other/v1")!=1,"wrong context");
        require(verify_msg(other,sig[0],len[0],msg[0],context)!=1,"wrong key");
        qsort(st,NS,sizeof(double),cmp);qsort(vt,NV,sizeof(double),cmp);
        printf("%s,%zu,%zu,%.6f,%.6f,%.6f,%.6f,%.6f,%.6f,%.6f,5\n",algs[a],pklen,sizes[a],kg,st[NS/2],st[0],st[NS-1],(vt[NV/2-1]+vt[NV/2])/2,vt[(95*NV+99)/100-1],vt[NV-1]);fflush(stdout);
        for(int i=0;i<NS;i++)free(sig[i]);
        EVP_PKEY_free(k);EVP_PKEY_free(other);
    }return 0;
}
