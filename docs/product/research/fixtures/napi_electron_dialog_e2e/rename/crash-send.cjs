const addon=require(process.env.ADDON);
(async()=>{await addon.start(process.env.NODE_URL,"devnet");await addon.openWallet("wa");
 const before=JSON.parse(await addon.listOperations()).length;
 process.env.QASPA_SPIKE_PAUSE_RENAME_INDEX=process.env.SPIKE_TARGET_INDEX;
 console.log("ARMED "+JSON.stringify({pid:process.pid,before,index:process.env.SPIKE_TARGET_INDEX,amount:process.env.SPIKE_AMOUNT}));
 const op=JSON.parse(await addon.send(process.env.SPIKE_DEST,process.env.SPIKE_AMOUNT,"50000000"));
 console.log("UNEXPECTED_RETURN "+JSON.stringify(op));await addon.stop();process.exitCode=2;
})().catch(e=>{console.error("SEND_ERROR "+e.message);process.exitCode=1});
