const fs=require("fs"),crypto=require("crypto"),assert=require("assert");
const addon=require(process.env.ADDON);
const hash=()=>crypto.createHash("sha256").update(fs.readFileSync(process.env.SPIKE_WALLET_FILE)).digest("hex");
(async()=>{await addon.start(process.env.NODE_URL,"devnet");await addon.openWallet("wa");try{
 const before=JSON.parse(await addon.listOperations()).length, fileBefore=hash();
 const a=JSON.parse(await addon.previewPayment(process.env.SPIKE_DEST,"1500000000"));
 const b=JSON.parse(await addon.previewPayment(process.env.SPIKE_DEST,"1500000000"));
 const after=JSON.parse(await addon.listOperations()).length, fileAfter=hash();
 assert.deepStrictEqual(a,b);assert.equal(before,after);assert.equal(fileBefore,fileAfter);
 assert.equal(a.signed,false);assert.equal(a.reserved,false);assert.equal(a.amount,"1500000000");
 assert.equal(BigInt(a.amount)+BigInt(a.fee),BigInt(a.debit));
 console.log("PREVIEW "+JSON.stringify(a));console.log("NO_WRITE "+JSON.stringify({before,after,fileHashEqual:fileBefore===fileAfter,repeatEqual:true}));
 }finally{console.log("STOP "+await addon.stop());}})().catch(e=>{console.error(e);process.exitCode=1});
