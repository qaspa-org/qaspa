// Spike worker: one wallet process. usage: node worker.cjs <scenario> [args]; env: ADDON, QASPA_SPIKE_SECRET_FILE, HOME, NODE_URL
const addon = require(process.env.ADDON);
const out = (k, v) => console.log(k + ' ' + (typeof v === 'string' ? v : JSON.stringify(v)));
const J = (s) => JSON.parse(s);
(async () => {
  const argv = process.argv; const mi = argv.findIndex((x) => /main\.cjs$/.test(x)); const [cmd, ...a] = argv.slice(mi >= 0 ? mi + 1 : 2);
  const url = process.env.NODE_URL, net = 'devnet';
  await addon.start(url, net);
  out('STARTED', process.pid);
  try {
    if (cmd === 'create') { out('CREATED', J(await addon.createWalletWithKeys(a[0], a[1]))); }
    else {
      await addon.openWallet(a[0]);
      out('OPENED', a[0]);
      if (cmd === 'info') { out('PAYOUT', J(await addon.payoutAddress())); out('BAL', J(await addon.balance())); out('OPS', J(await addon.listOperations())); }
      else if (cmd === 'signedtx') { const t = J(await addon.signedTx(a[1])); out('SIGNEDTX', { txid: t.txid, full_hash: t.full_hash, len: t.len, sha256: require('crypto').createHash('sha256').update(Buffer.from(t.tx_hex, 'hex')).digest('hex') }); }
      else if (cmd === 'extend') { out('EXT', J(await addon.extendKeys(a[1]))); }
      else if (cmd === 'addr') { out('ADDR', J(await addon.newAddress(a[1]))); }
      else if (cmd === 'send') { out('SEND_BEGIN', ''); out('SENT', J(await addon.send(a[1], a[2], a[3]))); }
      else if (cmd === 'recover') {
        for (const op of J(await addon.listOperations())) {
          out('OP_BEFORE', op); if (op.txid) { const t = J(await addon.signedTx(op.id)); out('SIGNEDTX_BEFORE', { id: op.id, full_hash: t.full_hash, sha256: require('crypto').createHash('sha256').update(Buffer.from(t.tx_hex, 'hex')).digest('hex') }); }
          const rec = J(await addon.operation(op.id, true)); out('OP_RECONCILED', rec);
          if (!['accepted','cancelled','abandoned'].includes(rec.state)) { try { const r = J(await addon.resume(op.id)); out('OP_RESUMED', r); const t = J(await addon.signedTx(op.id)); out('SIGNEDTX_AFTER', { id: op.id, full_hash: t.full_hash, sha256: require('crypto').createHash('sha256').update(Buffer.from(t.tx_hex, 'hex')).digest('hex') }); } catch (e) { out('OP_RESUME_ERR', String(e.message)); } }
        }
        out('BAL', J(await addon.balance()));
        out('OPS', J(await addon.listOperations()));
      } else if (cmd === 'cycles') {
        const fs = require('fs'); const stat = () => ({ threads: fs.readdirSync('/proc/self/task').length, fds: fs.readdirSync('/proc/self/fd').length });
        const to = [];
        for (let i = 0; i < Number(a[1]); i++) {
          const b = J(await addon.balance()).total;
          const st = J(await addon.stop());
          await new Promise(r => setTimeout(r, 6000));
          out('CYCLE', { i, bal: b, timed_out: st.timed_out_steps, after_stop: stat() });
          await addon.start(url, net); await addon.openWallet(a[0]);
        }
      } else if (cmd === 'lifecycle') {
        out('BAL1', J(await addon.balance()).total);
        await addon.stop(); out('STOPPED', '');
        await addon.start(url, net); await addon.openWallet(a[0]); out('REOPENED', '');
        out('BAL2', J(await addon.balance()).total);
      }
    }
  } catch (e) { out('ERR', String(e.message || e)); process.exitCode = 1; }
  try { out('STOPPED', await addon.stop()); } catch (e) { out('STOP_ERR', String(e.message)); }
  process.exit();
})();
