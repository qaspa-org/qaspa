// Shared by live and cached dashboard rendering. Finite periods use only
// the retained, date-filtered block history. All-time views also use lifetime
// counters, including disconnected workers and the internal CPU miner.
function collectBlockChartCounts(stats, blocks, walletFilter, lifetime) {
  const filter = String(walletFilter ?? '').trim();
  const rows = new Map();
  function add(row, field, count) {
    const instance = String(row.instance || '-');
    const worker = String(row.worker || '-');
    const wallet = String(row.wallet || '');
    if (filter && !wallet.includes(filter)) return;
    if (!Number.isFinite(count) || count <= 0) return;
    const key = JSON.stringify([instance, worker, wallet]);
    if (!rows.has(key)) rows.set(key, { instance, worker, wallet, history: 0, total: 0 });
    rows.get(key)[field] += count;
  }

  if (lifetime) {
    const totals = Array.isArray(stats?.blockTotals) ? stats.blockTotals : [...(stats?.workers || [])];
    // Backward-compatible fallback for older server or cached responses.
    if (!Array.isArray(stats?.blockTotals) && stats?.internalCpu && !totals.some(w => w.worker === 'InternalCPU')) {
      totals.push({
        instance: '-', worker: 'InternalCPU', wallet: stats.internalCpu.wallet,
        blocks: stats.internalCpu.blocksAccepted,
      });
    }
    for (const row of totals) add(row, 'total', Number(row.blocks));
  }
  for (const block of (blocks || [])) add(block, 'history', 1);

  // Recent/cached history and lifetime counters overlap; never add them.
  return [...rows.values()].map(({ instance, worker, wallet, history, total }) => ({
    instance, worker, wallet, blocks: Math.max(history, total),
  }));
}

if (typeof module !== 'undefined' && module.exports) {
  module.exports = { collectBlockChartCounts };
}
