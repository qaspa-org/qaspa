const fs=require("fs"),crypto=require("crypto"),assert=require("assert");const addon=require(process.env.ADDON);
const line=fs.readFileSync(process.env.SPIKE_SEND_LOG,"utf8").split("\n").find(x=>x.startsWith("SENT "));assert(line);const sent=JSON.parse(line.slice(5));
const sha=t=>crypto.createHash("sha256").update(Buffer.from(t.tx_hex,"hex")).digest("hex");
(async()=>{await addon.start(process.env.NODE_URL,"devnet");await addon.openWallet("fresh");try{
 const before=JSON.parse(await addon.signedTx(sent.id));let outcome;
 try{const op=JSON.parse(await addon.resume(sent.id));outcome={ok:true,state:op.state};}catch(e){outcome={ok:false,error:String(e.message)};}
 const after=JSON.parse(await addon.signedTx(sent.id));const op=JSON.parse(await addon.operation(sent.id,false));
 assert.equal(before.txid,after.txid);assert.equal(before.full_hash,after.full_hash);assert.equal(sha(before),sha(after));assert.equal(after.txid,sent.txid);
 console.log("RESUME "+JSON.stringify({outcome,before:{txid:before.txid,fullHash:before.full_hash,sha256:sha(before)},after:{txid:after.txid,fullHash:after.full_hash,sha256:sha(after)},state:op.state,attempts:op.attempts}));
 }finally{console.log("STOP "+await addon.stop());}})().catch(e=>{console.error(e);process.exitCode=1});
