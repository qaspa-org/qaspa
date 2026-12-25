// Electron main for the UI spike: BrowserWindow (contextIsolation, sandbox, preload) -> IPC -> main -> napi.
const { app, BrowserWindow, ipcMain, dialog } = require('electron');
const path = require('path'); const crypto = require('crypto'); const { pathToFileURL } = require('url');
if (process.env.QASPA_TEST_DIALOG) throw new Error("test dialog seam must be absent");
app.setPath("userData", process.env.SPIKE_USERDATA);
const addon = require(process.env.ADDON); const J = JSON.parse;
const INDEX = path.join(__dirname, 'ui', 'index.html'); const INDEX_URL = pathToFileURL(INDEX).href;
const pending = new Map(); // token -> { intent, webContentsId, created }  (kept in main only)
let win; let dialogCount = 0;
const trusted = (e) => e.sender === win.webContents && e.senderFrame && e.senderFrame.parent === null && e.senderFrame.url === INDEX_URL;
const log = (k, v) => console.log(k + ' ' + JSON.stringify(v));

ipcMain.handle('payment:request', async (e, i) => {
  if (!trusted(e)) throw new Error('untrusted sender');
  const intent = { destination: i.destination, amount: i.amount, maxFee: i.maxFee };
  const raw = J(await addon.previewPayment(intent.destination, intent.amount));
  if (BigInt(raw.fee) > BigInt(intent.maxFee)) throw new Error('estimated fee exceeds limit');
  const summary = { network: raw.network, destination: raw.destination, amount: raw.amount, fee: raw.fee, debit: raw.debit, change: raw.change };
  const token = crypto.randomBytes(16).toString('hex');
  pending.set(token, { intent, summary, wc: e.sender.id });
  return { token, summary };
});
ipcMain.handle('payment:confirm', async (e, token) => {
  if (!trusted(e)) throw new Error('untrusted sender');
  const p = pending.get(token); if (!p || p.wc !== e.sender.id) throw new Error('invalid or used token');
  pending.delete(token); // single use
  const text = `Network: ${p.summary.network}\nDestination: ${p.summary.destination}\nReceive: ${p.summary.amount} sompi\nEstimated fee: ${p.summary.fee} sompi\nEstimated total debit: ${p.summary.debit} sompi\nEstimated change: ${p.summary.change} sompi`; // Rust preview retained in main
  dialogCount += 1; log('DIALOG_OPEN', { sequence: dialogCount });
  const r = await dialog.showMessageBox(win, { type: 'none', buttons: ['Send', 'Cancel'], defaultId: 1, cancelId: 1, message: 'Confirm payment', detail: text });
  log('DIALOG', { shown: text, response: r.response });
  if (r.response !== 0) return { sent: false };
  const op = J(await addon.send(p.intent.destination, p.intent.amount, p.intent.maxFee));
  log('PREVIEW_MATCH', { fee: op.fee === p.summary.fee, amount: op.amount === p.summary.amount, change: (op.change ?? '0') === p.summary.change, actualFee: op.fee, actualChange: op.change });
  return { sent: true, op };
});

app.whenReady().then(async () => {
  const [dest] = process.argv.slice(process.argv.findIndex((x) => /ui-main-preview\.cjs$/.test(x)) + 1);
  await addon.start(process.env.NODE_URL, 'devnet'); await addon.openWallet('fresh');
  win = new BrowserWindow({ show: false, webPreferences: { contextIsolation: true, sandbox: true, nodeIntegration: false, preload: path.join(__dirname, 'ui', 'preload.cjs'), webSecurity: true } });
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' })); win.webContents.on('will-navigate', (ev) => ev.preventDefault());
  await win.loadFile(INDEX);
  const R = (code) => win.webContents.executeJavaScript(code, true).catch((e) => ({ error: String(e.message || e) }));
  const nOps = async () => J(await addon.listOperations()).length;
  const base = await nOps();
  log('T0 sandboxed-renderer', await R('({require: typeof require, process: typeof process, ipcRenderer: typeof ipcRenderer, exposed: Object.keys(window.qaspa)})'));
  log('T0 process-sandboxed', await win.webContents.executeJavaScript('true') && 'isSandboxed=' + (process.argv.includes('--no-sandbox') ? 'no' : 'yes'));
  const intent = `{destination:${JSON.stringify(dest)},amount:"1500000000",maxFee:"50000000"}`;
  const req = await R(`window.uiRequest(${intent})`); log('T1 summary-shown', { token: !!req.token, summary: req.summary, dom: await R('document.getElementById("summary").innerText.length > 10') });
  log('T2 wrong-token', await R('window.qaspa.confirmPayment("deadbeef")'));
  // T3: a second window (other origin) with the same preload must be refused
  const evil = new BrowserWindow({ show: false, webPreferences: { contextIsolation: true, sandbox: true, preload: path.join(__dirname, 'ui', 'preload.cjs') } });
  await evil.loadURL('data:text/html,<html></html>');
  log('T3 foreign-window', await evil.webContents.executeJavaScript(`window.qaspa.requestPayment({destination:${JSON.stringify(dest)},amount:"1",maxFee:"1"}).catch(e=>({error:String(e.message)}))`));
  log('T3b foreign-window-steals-token', await evil.webContents.executeJavaScript(`window.qaspa.confirmPayment(${JSON.stringify(req.token)}).catch(e=>({error:String(e.message)}))`));
  log('T4 ops-unchanged-before-approval', { base, now: await nOps() });
  // T5 deny
  log('T5 deny', await R('window.qaspa.confirmPayment(' + JSON.stringify(req.token) + ').catch(e=>({error:String(e.message)}))')); log('T5 ops', { base, now: await nOps() });
  log('T5b replay-used-token', await R('window.qaspa.confirmPayment(' + JSON.stringify(req.token) + ').catch(e=>({error:String(e.message)}))'));
  // T6 approve
  const req2 = await R(`window.uiRequest(${intent})`);
  const done = await R('window.qaspa.confirmPayment(' + JSON.stringify(req2.token) + ')'); log('T6 approve', { sent: done.sent, id: done.op && done.op.id, state: done.op && done.op.state });
  log('T7 replay-after-send', await R('window.qaspa.confirmPayment(' + JSON.stringify(req2.token) + ').catch(e=>({error:String(e.message)}))'));
  log('T7 ops', { base, now: await nOps() });
  try { log('STOP', J(await addon.stop())); } catch (e) { log('STOP_ERR', String(e)); }
  app.exit(0);
});
