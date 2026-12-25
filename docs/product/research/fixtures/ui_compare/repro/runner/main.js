"use strict";
var __importDefault = (this && this.__importDefault) || function (mod) {
    return (mod && mod.__esModule) ? mod : { "default": mod };
};
Object.defineProperty(exports, "__esModule", { value: true });
const electron_1 = require("electron");
const node_fs_1 = __importDefault(require("node:fs"));
const node_path_1 = __importDefault(require("node:path"));
const node_url_1 = require("node:url");
const SCHEME = 'app';
const HOST = 'qaspa';
const ORIGIN = `${SCHEME}://${HOST}`;
const WEB_ROOT = process.env.SPIKE_WEB_ROOT ?? node_path_1.default.resolve(__dirname, '../../app/dist');
if (process.env.SPIKE_USERDATA)
    electron_1.app.setPath('userData', process.env.SPIKE_USERDATA);
electron_1.protocol.registerSchemesAsPrivileged([
    { scheme: SCHEME, privileges: { standard: true, secure: true, supportFetchAPI: true, stream: true } },
]);
// Expo-web injects <style> at runtime (react-native-web), hence style-src 'unsafe-inline'. Scripts: self only.
const CSP = process.env.SPIKE_CSP ?? "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'";
let win = null;
let pendingLink = null;
let rendererReady = false;
// ---- static server with SPA fallback (history routing) ----
function resolveFile(urlPath) {
    const rel = decodeURIComponent(urlPath).replace(/^\/+/, '');
    const abs = node_path_1.default.resolve(WEB_ROOT, rel);
    const inside = abs === WEB_ROOT || abs.startsWith(WEB_ROOT + node_path_1.default.sep);
    if (inside && node_fs_1.default.existsSync(abs) && node_fs_1.default.statSync(abs).isFile())
        return abs;
    // fallback only for extension-less (route) paths; missing assets stay 404
    if (node_path_1.default.extname(rel) === '')
        return node_path_1.default.join(WEB_ROOT, 'index.html');
    return '';
}
function registerProtocol() {
    electron_1.protocol.handle(SCHEME, async (req) => {
        const u = new URL(req.url);
        if (u.host !== HOST)
            return new Response('bad host', { status: 404 });
        const file = resolveFile(u.pathname);
        if (!file)
            return new Response('not found', { status: 404 });
        const res = await electron_1.net.fetch((0, node_url_1.pathToFileURL)(file).toString());
        const h = new Headers(res.headers);
        h.set('Content-Security-Policy', CSP);
        return new Response(res.body, { status: res.status, headers: h });
    });
}
// ---- deep links: qaspa://send?to=... ----
const ALLOWED_HOSTS = new Set(['send', 'settings']);
function parseDeepLink(raw) {
    try {
        const u = new URL(raw);
        if (u.protocol !== 'qaspa:' || !ALLOWED_HOSTS.has(u.hostname))
            return null;
        const out = new URL(`/${u.hostname}`, ORIGIN);
        const to = u.searchParams.get('to');
        if (u.hostname === 'send' && to && /^[a-z0-9]{1,128}$/i.test(to))
            out.searchParams.set('to', to);
        return out.pathname + out.search; // path only, never a URL from the outside
    }
    catch {
        return null;
    }
}
function deliver(link) {
    pendingLink = link;
    if (win && rendererReady) {
        win.webContents.send('deeplink', link);
        pendingLink = null;
        if (win.isMinimized())
            win.restore();
        win.focus();
    }
}
function handleRaw(raw) { const l = parseDeepLink(raw); if (l)
    deliver(l); }
// ---- vault via safeStorage ----
const vaultFile = () => node_path_1.default.join(electron_1.app.getPath('userData'), 'vault.json');
function readVault() { try {
    return JSON.parse(node_fs_1.default.readFileSync(vaultFile(), 'utf8'));
}
catch {
    return {};
} }
function writeVault(v) { node_fs_1.default.mkdirSync(node_path_1.default.dirname(vaultFile()), { recursive: true }); node_fs_1.default.writeFileSync(vaultFile(), JSON.stringify(v), { mode: 0o600 }); }
function backend() {
    if (process.platform === 'linux')
        return electron_1.safeStorage.getSelectedStorageBackend(); // Linux-only API
    return process.platform === 'darwin' ? 'keychain' : 'dpapi';
}
function vaultStatus() {
    if (!electron_1.safeStorage.isEncryptionAvailable())
        return { available: false, reason: 'encryption unavailable' };
    const b = backend();
    if (b === 'basic_text' || b === 'unknown')
        return { available: false, backend: b, reason: 'weak/unknown backend (plaintext fallback)' };
    return { available: true, backend: b, hardwareBacked: false };
}
// NB: URL.origin is 'null' for custom schemes in Node, so compare protocol+host explicitly
function isOurs(raw) { try {
    const u = new URL(raw);
    return u.protocol === `${SCHEME}:` && u.host === HOST;
}
catch {
    return false;
} }
function trusted(e) { return isOurs(e.senderFrame?.url ?? ''); }
function guard(fn) {
    return (e, ...a) => {
        if (!trusted(e))
            throw new Error('untrusted sender');
        return fn(...a);
    };
}
const keyOk = (k) => typeof k === 'string' && /^[\w.-]{1,64}$/.test(k);
function registerVault() {
    electron_1.ipcMain.handle('vault:capabilities', guard(() => vaultStatus()));
    electron_1.ipcMain.handle('vault:set', guard((k, v) => {
        if (!keyOk(k) || typeof v !== 'string' || v.length > 1 << 16)
            throw new Error('bad args');
        if (!vaultStatus().available)
            throw new Error('vault unavailable');
        const all = readVault();
        all[k] = electron_1.safeStorage.encryptString(v).toString('base64');
        writeVault(all);
    }));
    electron_1.ipcMain.handle('vault:get', guard((k) => {
        if (!keyOk(k))
            throw new Error('bad args');
        if (!vaultStatus().available)
            throw new Error('vault unavailable');
        const b = readVault()[k];
        return b ? electron_1.safeStorage.decryptString(Buffer.from(b, 'base64')) : null;
    }));
    electron_1.ipcMain.handle('vault:delete', guard((k) => { if (!keyOk(k))
        throw new Error('bad args'); const all = readVault(); delete all[k]; writeVault(all); }));
    electron_1.ipcMain.on('deeplink:ready', (e) => {
        if (isOurs(e.senderFrame?.url ?? '')) {
            rendererReady = true;
            if (pendingLink)
                deliver(pendingLink);
        }
    });
}
function createWindow(startPath = '/') {
    rendererReady = false;
    win = new electron_1.BrowserWindow({
        width: 1100, height: 760, show: process.env.SPIKE_HEADLESS !== '1',
        webPreferences: { preload: node_path_1.default.join(__dirname, 'preload.js'), contextIsolation: true, sandbox: true, nodeIntegration: false, webSecurity: true },
    });
    win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
    win.webContents.on('will-navigate', (e, url) => { if (!isOurs(url))
        e.preventDefault(); });
    win.on('closed', () => { win = null; });
    void win.loadURL(ORIGIN + startPath);
}
// Isolated test: no OS protocol registration.
if (!electron_1.app.requestSingleInstanceLock()) {
    electron_1.app.quit();
}
else {
    electron_1.app.on('second-instance', (_e, argv) => { const raw = argv.find((a) => a.startsWith('qaspa://')); if (raw)
        handleRaw(raw);
    else
        win?.focus(); });
    electron_1.app.on('open-url', (e, url) => { e.preventDefault(); handleRaw(url); }); // macOS
    const cold = process.argv.find((a) => a.startsWith('qaspa://'));
    if (cold)
        handleRaw(cold);
    void electron_1.app.whenReady().then(() => {
        electron_1.session.defaultSession.setPermissionRequestHandler((_wc, _p, cb) => cb(false));
        registerProtocol();
        registerVault();
        createWindow(process.env.SPIKE_START_PATH ?? '/');
        if (process.env.SPIKE_DEBUG_PORT)
            void 0;
    });
    electron_1.app.on('window-all-closed', () => electron_1.app.quit());
}
