const net=require("net");
const server=net.createServer(client=>{
 const peer=net.connect({host:"127.0.0.1",port:26971});
 client.on("error",()=>peer.destroy());peer.on("error",()=>client.destroy());
 client.pipe(peer).pipe(client);console.log("BRIDGE_CONNECT");
});
server.listen(26962,"127.0.0.1",()=>console.log("BRIDGE_READY"));
process.on("SIGTERM",()=>server.close(()=>process.exit(0)));
