// Records the real Socket.IO server's hints for integrated.sh: one JSON line per connect, disconnect and new-block
// event. It joins the "blocks" room again after every reconnect, as the explorer does. It keeps no balance: the
// checkpoint test treats each hint only as a reason to refetch the authoritative API.
// usage: node socket-recorder.mjs <socket url> <output.jsonl>   (socket.io-client from services/explorer)
import { createRequire } from "node:module";
import { appendFileSync } from "node:fs";

const [url, out] = process.argv.slice(2);
const require = createRequire(new URL("../../explorer/package.json", import.meta.url));
const { io } = require("socket.io-client");
const log = (e) => appendFileSync(out, JSON.stringify({ t: Date.now(), ...e }) + "\n");

const socket = io(url, { path: "/ws/socket.io", transports: ["websocket"], reconnectionDelayMax: 2000 });
socket.on("connect", () => {
  log({ type: "connect" });
  socket.emit("join-room", "blocks");
});
socket.on("disconnect", (reason) => log({ type: "disconnect", reason }));
socket.on("new-block", (b) =>
  log({ type: "new-block", block_hash: b.block_hash, daa: String(b.daaScore), chain: b.isChainBlock }),
);
process.on("SIGTERM", () => {
  socket.close();
  process.exit(0);
});
