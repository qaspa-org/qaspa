import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { extname, resolve, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { WebSocket, WebSocketServer } from "../shared/live-ui/kgi/node_modules/ws/wrapper.mjs";

const root = fileURLToPath(new URL("../out/", import.meta.url));
const mime = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".png": "image/png", ".ico": "image/x-icon", ".json": "application/json", ".txt": "text/plain; charset=utf-8", ".webp": "image/webp" };

export async function startServer({ port = 0, dagSource, liveSocket } = {}) {
  const base = resolve(root);
  await stat(resolve(base, "index.html"));
  const server = createServer(async (req, res) => {
    try {
      const path = decodeURIComponent(new URL(req.url ?? "/", "http://localhost").pathname);
      if (path === "/api/landing-dag" && dagSource) {
        const result = await dagSource();
        res.writeHead(result.status, {"Content-Type":"application/json; charset=utf-8","Cache-Control":"no-store"});
        res.end(JSON.stringify(result.body));
        return;
      }
      let file = resolve(base, "." + path);
      if (file !== base && !file.startsWith(base + sep)) {
        res.writeHead(404).end(); return;
      }
      const info = await stat(file);
      if (info.isDirectory()) file = resolve(file, "index.html");
      const bytes = await readFile(file);
      res.writeHead(200, { "Content-Type": mime[extname(file)] ?? "application/octet-stream", "Cache-Control": "no-store" });
      res.end(req.method === "HEAD" ? undefined : bytes);
    } catch {
      res.writeHead(404).end("Not found");
    }
  });
  // Test-only loopback fixture or tunnel to the real isolated Socket.IO server.
  // The production static deployment uses the existing /ws/socket.io proxy.
  const sockets = new WebSocketServer({noServer:true,maxPayload:1024*1024});
  const joined=new Set();
  let socketEvents=0;
  const observedHeaders=new Map();
  function recordEvent(event){
    if(!event?.dag?.hash)return;
    const key=event.dag.session+":"+event.dag.hash;
    if(!observedHeaders.has(key))observedHeaders.set(key,{...event.dag,receivedAt:performance.now()});
    if(observedHeaders.size>1024)observedHeaders.delete(observedHeaders.keys().next().value);
  }
  server.on("upgrade",(request,connection,head)=>{
    if(!dagSource||!request.url?.startsWith("/ws/socket.io/")){connection.destroy();return;}
    sockets.handleUpgrade(request,connection,head,client=>{
      if(liveSocket){
        const upstream=new WebSocket(liveSocket.replace(/^http/,"ws")+request.url);
        const buffered=[];
        upstream.on("open",()=>{for(const [data,binary] of buffered)upstream.send(data,{binary});buffered.length=0;});
        client.on("message",(data,binary)=>{if(upstream.readyState===WebSocket.OPEN)upstream.send(data,{binary});else if(buffered.length<8)buffered.push([data,binary]);else client.close();});
        upstream.on("message",(data,binary)=>{if(!binary&&String(data).startsWith('42["new-block",')){socketEvents++;recordEvent(JSON.parse(String(data).slice(2))[1]);}if(client.readyState===WebSocket.OPEN)client.send(data,{binary});});
        upstream.on("error",()=>client.close());upstream.on("close",()=>client.close());
        client.on("close",()=>upstream.close());client.on("error",()=>upstream.close());
        return;
      }
      client.send('0'+JSON.stringify({sid:"qaspa-fixture",upgrades:[],pingInterval:25000,pingTimeout:20000,maxPayload:1000000}));
      const ping=setInterval(()=>{if(client.readyState===WebSocket.OPEN)client.send("2");},10000);
      client.on("message",raw=>{
        const packet=String(raw);
        if(packet.startsWith("40"))client.send('40{"sid":"qaspa-fixture"}');
        if(packet.startsWith('42["join-room","blocks"'))joined.add(client);
      });
      client.on("close",()=>{clearInterval(ping);joined.delete(client);});
    });
  });
  await new Promise((resolveListen, reject) => {
    server.once("error", reject);
    server.listen(port, "127.0.0.1", resolveListen);
  });
  const address = server.address();
  return {
    url: "http://127.0.0.1:" + address.port,
    wake: (hash,dag)=>{const event={block_hash:hash,...(dag?{dag}:{})};recordEvent(event);for(const client of joined)if(client.readyState===WebSocket.OPEN){client.send("42"+JSON.stringify(["new-block",event]));socketEvents++;}},
    observedHeaders:()=>[...observedHeaders.values()],
    joinedCount: ()=>joined.size,
    socketEvents: ()=>socketEvents,
    close: () => {
      for (const client of sockets.clients) client.terminate();
      sockets.close();
      return new Promise((done, reject) => {
        server.close(error => error ? reject(error) : done());
        server.closeAllConnections();
      });
    },
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const { url } = await startServer({ port: Number(process.env.PORT ?? 4173) });
  console.log("Qaspa static export:", url);
}
