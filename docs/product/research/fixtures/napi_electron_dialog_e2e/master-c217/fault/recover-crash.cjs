const fs=require("fs"),crypto=require("crypto"),assert=require("assert");const addon=require(process.env.ADDON);
const log=fs.readFileSync(process.env.SPIKE_CRASH_LOG,"utf8");const line=log.split("\n").find(x=>x.startsWith("ARMED "));assert(line);const armed=JSON.parse(line.slice(6));
const sha=t=>crypto.createHash("sha256").update(Buffer.from(t.tx_hex,"hex")).digest("hex");
(async()=>{await addon.start(process.env.NODE_URL,"devnet");await addon.openWallet("fresh");try{
 const ops=JSON.parse(await addon.listOperations()),matches=ops.filter(x=>x.amount===armed.amount&&x.destination===process.env.SPIKE_DEST);
 console.log("REOPEN "+JSON.stringify({before:armed.before,after:ops.length,matches:matches.map(x=>({id:x.id,state:x.state,txid:x.txid,fullHash:x.full_hash}))}));
 assert.equal(ops.length,armed.before+1);assert.equal(matches.length,1);const op=matches[0];assert.equal(op.state,process.env.SPIKE_EXPECT_STATE);
 let before=null;if(op.txid){const t=JSON.parse(await addon.signedTx(op.id));before={txid:t.txid,fullHash:t.full_hash,sha256:sha(t)};}
 const resumed=JSON.parse(await addon.resume(op.id));const t=JSON.parse(await addon.signedTx(op.id));const after={txid:t.txid,fullHash:t.full_hash,sha256:sha(t)};
 if(before)assert.deepStrictEqual(after,before);
 console.log("RESUMED "+JSON.stringify({id:resumed.id,state:resumed.state,amount:resumed.amount,txid:resumed.txid,before,after}));
 }finally{console.log("STOP "+await addon.stop());}})().catch(e=>{console.error(e);process.exitCode=1});
