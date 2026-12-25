// Research-only wrapper for `node -r ... expo/bin/cli serve ...`.
// Expo serve binds all interfaces by default. Restrict only the explicitly
// configured test port to loopback; do not use this as a production server.
const net = require('node:net');
const port = Number(process.env.SPIKE_BIND_PORT);
if (!Number.isInteger(port) || port < 1024 || port > 65535) throw new Error('SPIKE_BIND_PORT must name the disposable test port');
const listen = net.Server.prototype.listen;
net.Server.prototype.listen = function (...args) {
  if (args[0] === port && typeof args[1] !== 'string') args.splice(1, 0, '127.0.0.1');
  return listen.apply(this, args);
};
