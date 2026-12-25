const addon=require(process.env.ADDON);
(async()=>{await addon.start(process.env.NODE_URL,"devnet");try{console.log("CHAIN "+await addon.chainInfo());}finally{console.log("STOP "+await addon.stop());}})().catch(e=>{console.error(e);process.exitCode=1});
