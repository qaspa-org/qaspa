const fs=require("fs"),assert=require("assert");const addon=require(process.env.ADDON);
const line=fs.readFileSync(process.env.SPIKE_SEND_LOG,"utf8").split("\n").find(x=>x.startsWith("SENT "));assert(line);const sent=JSON.parse(line.slice(5));
(async()=>{await addon.start(process.env.NODE_URL,"devnet");await addon.openWallet("wa");try{
 const info=JSON.parse(await addon.chainInfo());const op=JSON.parse(await addon.operation(sent.id,true));
 const delta=process.env.SPIKE_START_HASH ? JSON.parse(await addon.chainDelta(process.env.SPIKE_START_HASH)) : null;
 console.log("OBSERVATION "+JSON.stringify({info,op:{id:op.id,state:op.state,amount:op.amount,txid:op.txid,full_hash:op.full_hash},delta}));
 if(!process.env.SPIKE_START_HASH)assert.equal(op.state,"accepted");
 }finally{console.log("STOP "+await addon.stop());}})().catch(e=>{console.error(e);process.exitCode=1});
