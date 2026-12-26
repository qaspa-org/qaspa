import { Socket } from 'node:net';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { configSchema } from '../../src/config/schema';
import { initInstanceId } from '../../src/instance-identity';
import { StratumConnection } from '../../src/stratum/connection';
import { StratumServer } from '../../src/stratum/server';
import logger from '../../src/utils/logger';

initInstanceId('ab');
const config = configSchema.parse({
  network: {},
  database: { url: 'postgres://localhost/test' },
  redis: { url: 'redis://localhost' },
  pool: { address: 'test' },
  stratum: {},
  monitoring: {},
  multiInstance: { enabled: true },
});

describe('Stratum socket before and during admission', () => {
  afterEach(() => vi.restoreAllMocks());

  it('survives a reset during the shared ban lookup and does not occupy a slot', async () => {
    const server = new StratumServer(config);
    let finishLookup: (banned: boolean) => void = () => undefined;
    vi.spyOn(server['protection'], 'isBannedAsync').mockReturnValue(
      new Promise((resolve) => { finishLookup = resolve; })
    );
    const socket = new Socket();
    const admission = server['handleConnectionAsync'](socket);

    // Without a listener this would be an uncaught exception.
    expect(() => socket.emit('error', new Error('ECONNRESET'))).not.toThrow();
    socket.destroy();
    finishLookup(false);
    await admission;

    expect(server.getStats().totalConnections).toBe(0);
  });

  it('escapes client text quoted by JSON parse errors', () => {
    const error = vi.spyOn(logger, 'error').mockReturnValue(logger);
    const socket = new Socket();
    new StratumConnection('test', socket, config, {
      onSubscribe: vi.fn(),
      onAuthorize: vi.fn(),
      onSubmit: vi.fn(),
      onDisconnect: vi.fn(),
    });
    try {
      socket.emit('data', Buffer.from('\u001b[31mx\rforged\n'));
      expect(error).toHaveBeenCalledTimes(1);
      // eslint-disable-next-line no-control-regex
      expect(String(error.mock.calls[0][0])).not.toMatch(/[\u001b\r]/);
    } finally {
      socket.destroy();
    }
  });
});
