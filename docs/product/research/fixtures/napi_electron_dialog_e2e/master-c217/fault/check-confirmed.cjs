const fs=require("fs"),crypto=require("crypto"),assert=require("assert"),addon=require(process.env.ADDON);
const line=fs.readFileSync(process.env.SPIKE_RECOVER_LOG,"utf8").split("\n").find(x=>x.startsWith("RESUMED "));assert(line);const resumed=JSON.parse(line.slice(8));
(async()=>{await addon.start(process.env.NODE_URL,"devnet");await addon.openWallet("fresh");try{
 const op=JSON.parse(await addon.operation(resumed.id,true));const t=JSON.parse(await addon.signedTx(op.id));const hash=crypto.createHash("sha256").update(Buffer.from(t.tx_hex,"hex")).digest("hex");
 console.log("CONFIRMED "+JSON.stringify({id:op.id,state:op.state,amount:op.amount,txid:op.txid,fullHash:t.full_hash,sha256:hash}));
 assert.equal(op.state,"accepted");assert.equal(op.txid,resumed.txid);assert.equal(hash,resumed.after.sha256);
 }finally{console.log("STOP "+await addon.stop());}})().catch(e=>{console.error(e);process.exitCode=1});
