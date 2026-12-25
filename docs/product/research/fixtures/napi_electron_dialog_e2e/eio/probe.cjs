const fs=require("fs"),crypto=require("crypto"),addon=require(process.env.ADDON);
const digest=()=>crypto.createHash("sha256").update(fs.readFileSync(process.env.WALLET_FILE)).digest("hex");
(async()=>{await addon.start(process.env.NODE_URL,"devnet");await addon.openWallet("wa");try{
let before=JSON.parse(await addon.listOperations());console.log("BEFORE "+JSON.stringify({count:before.length,hash:digest()}));
for(const amount of [process.env.AMOUNT,process.env.SECOND_AMOUNT]){try{let o=JSON.parse(await addon.send(process.env.DEST,amount,"50000000"));console.log("SEND_OK "+JSON.stringify({amount,id:o.id,state:o.state,txid:o.txid}));}catch(e){console.log("SEND_ERR "+JSON.stringify({amount,message:e.message,code:e.code}));}let ops=JSON.parse(await addon.listOperations());console.log("STATE "+JSON.stringify({count:ops.length,tail:ops.slice(-2).map(o=>({id:o.id,state:o.state,amount:o.amount,txid:o.txid})),hash:digest()}));}
}finally{console.log("STOP "+await addon.stop())}})().catch(e=>{console.error("FATAL "+e.stack);process.exitCode=1});
