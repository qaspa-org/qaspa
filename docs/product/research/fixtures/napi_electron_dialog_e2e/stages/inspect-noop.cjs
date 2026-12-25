const fs=require("fs"),path=require("path"),crypto=require("crypto"),assert=require("assert"),addon=require(process.env.ADDON);
const log=fs.readFileSync(process.env.SPIKE_CRASH_LOG,"utf8"),line=log.split("\n").find(x=>x.startsWith("ARMED "));assert(line);const armed=JSON.parse(line.slice(6));
const hash=()=>crypto.createHash("sha256").update(fs.readFileSync(process.env.SPIKE_WALLET_FILE)).digest("hex");
(async()=>{await addon.start(process.env.NODE_URL,"devnet");await addon.openWallet("wa");try{
 const ops=JSON.parse(await addon.listOperations()),matches=ops.filter(x=>x.amount===armed.amount&&x.destination===process.env.SPIKE_DEST);
 const temps=fs.readdirSync(path.dirname(process.env.SPIKE_WALLET_FILE)).filter(x=>/^wa\.wallet\..*\.tmp$/.test(x)).length;
 const same=hash()===armed.fileHash;console.log("NOOP_REOPEN "+JSON.stringify({before:armed.before,after:ops.length,matches:matches.length,fileHashEqual:same,leftoverTempFiles:temps}));
 assert.equal(ops.length,armed.before);assert.equal(matches.length,0);assert(same);assert(temps>=1);
 }finally{console.log("STOP "+await addon.stop());}})().catch(e=>{console.error(e);process.exitCode=1});
