// Electron main for the UI spike: BrowserWindow (contextIsolation, sandbox, preload) -> IPC -> main -> napi.
const { app, BrowserWindow, ipcMain, dialog } = require('electron');
const fs = require('fs'); const path = require('path'); const crypto = require('crypto'); const { pathToFileURL } = require('url');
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
  const dialogPromise = dialog.showMessageBox(win, { type: 'none', buttons: ['Send', 'Cancel'], defaultId: 1, cancelId: 1, message: 'Confirm payment', detail: text });
  // The isolated X11 driver writes the marker only after observing the dialog window.
  const deadline = Date.now() + 30000;
  while (!fs.existsSync(process.env.RACE_TRIGGER)) { if (Date.now() > deadline) throw new Error('dialog observation timeout'); await new Promise(r => setTimeout(r, 100)); }
  const intervening = J(await addon.send(p.intent.destination, '2500000000', p.intent.maxFee));
  log('INTERVENING', { state: intervening.state, amount: intervening.amount, inputs: intervening.inputs, txid: intervening.txid, change: intervening.change });
  const r = await dialogPromise;
  log('DIALOG', { shown: text, response: r.response });
  if (r.response !== 0) return { sent: false };
  const op = J(await addon.send(p.intent.destination, p.intent.amount, p.intent.maxFee));
  log('PREVIEW_MATCH', { fee: op.fee === p.summary.fee, amount: op.amount === p.summary.amount, change: (op.change ?? '0') === p.summary.change, actualFee: op.fee, actualChange: op.change });
  return { sent: true, op };
});

app.whenReady().then(async () => {
  const [dest] = process.argv.slice(process.argv.findIndex((x) => /ui-main-dialog-race\.cjs$/.test(x)) + 1);
  await addon.start(process.env.NODE_URL, 'devnet'); await addon.openWallet('fresh');
  win = new BrowserWindow({ show: false, webPreferences: { contextIsolation: true, sandbox: true, nodeIntegration: false, preload: path.join(__dirname, 'ui', 'preload.cjs'), webSecurity: true } });
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' })); win.webContents.on('will-navigate', (ev) => ev.preventDefault());
  await win.loadFile(INDEX);
  const R = (code) => win.webContents.executeJavaScript(code, true).catch((e) => ({ error: String(e.message || e) }));
  const req = await R(`window.uiRequest({destination:${JSON.stringify(dest)},amount:"1500000000",maxFee:"50000000"})`);
  log('SUMMARY', req.summary);
  const done = await R('window.qaspa.confirmPayment(' + JSON.stringify(req.token) + ').catch(e=>({error:String(e.message)}))');
  log('RESULT', done.error ? done : {sent:done.sent, state:done.op.state, id:done.op.id, txid:done.op.txid, inputs:done.op.inputs, change:done.op.change, fee:done.op.fee});
  try { log('STOP', J(await addon.stop())); } catch (e) { log('STOP_ERR', String(e)); }
  app.exit(0);
});
