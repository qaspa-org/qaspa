const fs=require("fs"), assert=require("assert");
const log=fs.readFileSync(process.env.SPIKE_DIALOG_LOG,"utf8");
const line=log.split("\n").find(x=>x.startsWith("T6 approve "));assert(line,"missing approved operation");
const approved=JSON.parse(line.slice("T6 approve ".length));assert.equal(approved.sent,true);assert(approved.id);
const addon=require(process.env.ADDON);
(async()=>{await addon.start(process.env.NODE_URL,"devnet");await addon.openWallet("fresh");try{const op=JSON.parse(await addon.operation(approved.id,true));console.log("RECONCILED "+JSON.stringify({id:op.id,state:op.state,amount:op.amount,fee:op.fee,txid:op.txid}));assert.equal(op.state,"accepted");assert.equal(op.amount,"1500000000");}finally{console.log("STOP "+await addon.stop());}})().catch(e=>{console.error(e);process.exitCode=1});
