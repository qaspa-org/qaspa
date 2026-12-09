const { test } = require('node:test');
const assert = require('node:assert/strict');
const { collectBlockChartCounts } = require('../static/js/block-chart.js');

const cpu = { instance: '-', worker: 'InternalCPU', wallet: 'wallet-a' };
const offline = { instance: '1', worker: 'offline', wallet: 'wallet-b' };
const active = { instance: '1', worker: 'active', wallet: 'wallet-a' };
const history = [{ ...cpu, hash: 'a' }, { ...offline, hash: 'b' }, { ...active, hash: 'c' }];
const stats = {
  workers: [{ ...active, blocks: 5 }],
  internalCpu: { wallet: 'wallet-a', blocksAccepted: 3 },
  blockTotals: [{ ...cpu, blocks: 3 }, { ...offline, blocks: 20 }, { ...active, blocks: 5 }],
};

test('all-time counters include offline and CPU workers without double counting history', () => {
  assert.deepEqual(collectBlockChartCounts(stats, history, '', true),
    [{ ...cpu, blocks: 3 }, { ...offline, blocks: 20 }, { ...active, blocks: 5 }]);
});

test('finite period uses the same filtered history as the table', () => {
  assert.deepEqual(collectBlockChartCounts(stats, history.slice(0, 2), '', false),
    [{ ...cpu, blocks: 1 }, { ...offline, blocks: 1 }]);
  assert.deepEqual(collectBlockChartCounts(stats, history, 'wallet-b', false),
    [{ ...offline, blocks: 1 }]);
});

test('legacy cached stats preserve CPU and disconnected historical blocks', () => {
  const legacy = { workers: stats.workers, internalCpu: stats.internalCpu };
  assert.deepEqual(collectBlockChartCounts(legacy, history, 'wallet-b', true),
    [{ ...offline, blocks: 1 }]);
  assert.deepEqual(collectBlockChartCounts(legacy, history, 'wallet-a', true),
    [{ ...active, blocks: 5 }, { ...cpu, blocks: 3 }]);
});
