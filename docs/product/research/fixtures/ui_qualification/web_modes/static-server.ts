import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, resolve, sep } from 'node:path';

const rootArg = process.env.SPIKE_ROOT;
const mode = process.env.SPIKE_MODE;
const port = Number(process.env.SPIKE_PORT);
const prefix = process.env.SPIKE_PREFIX ?? '';
if (!rootArg || !['single', 'static'].includes(mode ?? '') || !Number.isInteger(port) || port < 1024 || port > 65535) throw new Error('SPIKE_ROOT, SPIKE_MODE and loopback SPIKE_PORT required');
if (prefix && !/^\/[a-z-]+$/.test(prefix)) throw new Error('invalid prefix');
const root = resolve(rootArg);
const contentType: Record<string, string> = { '.html': 'text/html; charset=utf-8', '.js': 'application/javascript', '.css': 'text/css', '.json': 'application/json', '.png': 'image/png', '.svg': 'image/svg+xml', '.woff2': 'font/woff2' };
const styleHashes = [
  "'sha256-buGT/mp2qoT44Mqyg/kh9AWw2wJ508Y0KrOO0dSpDXQ='",
  "'sha256-rAsZX+hTi+JY/qoeWXnu23cP5TNQxUOmYfewnN6SCtY='",
  "'sha256-3hbe+wJYmN7OUk/JXWgkynQc6JDKTWozrEmnzNycB7w='",
];
const hashes = process.env.SPIKE_HASH_SET === 'all' ? styleHashes.join(' ') : process.env.SPIKE_HASH_SET === 'omit-reset' ? [styleHashes[0], styleHashes[2]].join(' ') : '';
if (hashes && !/^(?:\s*'sha256-[A-Za-z0-9+/]{43}='\s*)+$/.test(hashes)) throw new Error('invalid style hashes');
const policy = `default-src 'self'; script-src 'self'; style-src 'self' ${hashes}; img-src 'self' data:; font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'`;
const server = createServer(async (request, response) => {
  try {
    if (process.env.SPIKE_STRICT === '1') response.setHeader('Content-Security-Policy', policy);
    let pathname: string;
    try {
      pathname = new URL(request.url ?? '/', 'http://127.0.0.1').pathname;
    } catch {
      response.writeHead(400).end();
      return;
    }
    if (prefix && pathname !== prefix && !pathname.startsWith(`${prefix}/`)) { response.writeHead(404).end(); return; }
    const path = prefix ? pathname.slice(prefix.length) || '/' : pathname;
    const asset = extname(path) !== '';
    let relative = path === '/' ? '/index.html' : path;
    if (path !== '/' && !asset && mode === 'static') relative += '.html';
    let file = resolve(root, `.${relative}`);
    if (file !== root && !file.startsWith(root + sep)) { response.writeHead(400).end(); return; }
    let data = await readFile(file).catch(() => undefined);
    if (data === undefined) {
      if (mode !== 'single' || asset || !request.headers.accept?.includes('text/html')) {
        response.writeHead(404, { 'Content-Type': 'text/plain' }).end('not found');
        return;
      }
      file = resolve(root, 'index.html');
      data = await readFile(file);
    }
    response.writeHead(200, { 'Content-Type': contentType[extname(file)] ?? 'application/octet-stream' }).end(data);
  } catch {
    if (response.destroyed) return;
    if (response.headersSent) response.destroy();
    else response.writeHead(500, { 'Content-Type': 'text/plain' }).end('internal server error');
  }
});
server.listen(port, '127.0.0.1', () => console.log(JSON.stringify({ port, mode, prefix, strict: process.env.SPIKE_STRICT === '1' })));
