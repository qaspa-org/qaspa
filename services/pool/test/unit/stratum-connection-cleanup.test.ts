import { createConnection } from 'node:net';
import { expect, it, vi } from 'vitest';
import { configSchema } from '../../src/config/schema';
import { initInstanceId } from '../../src/instance-identity';
import { StratumServer } from '../../src/stratum/server';

it('releases the admission slot after a server-initiated disconnect', async () => {
  initInstanceId('stratum-test');
  const config = configSchema.parse({
    network: {},
    database: { url: 'postgres://localhost/test' },
    redis: { url: 'redis://localhost' },
    pool: { address: 'unused' },
    stratum: { maxConnections: 1 },
    monitoring: {},
  });
  // Let the OS select an available port for this fixture.
  config.stratum.port = 0;
  const server = new StratumServer(config);
  const onDisconnect = vi.fn();
  server.on('disconnect', onDisconnect);
  await server.start();

  const clients: ReturnType<typeof createConnection>[] = [];
  try {
    const address = server['server']?.address();
    if (!address || typeof address === 'string') throw new Error('Expected a TCP address');
    const connect = () => {
      const client = createConnection(address.port, '127.0.0.1');
      clients.push(client);
    };

    connect();
    await vi.waitFor(() => expect(server.getStats().totalConnections).toBe(1));
    const [connection] = server.getConnections();
    server.recordShare(connection.id, connection.remoteAddress, true);

    connection.close();
    connection.close();
    await vi.waitFor(() => expect(server.getStats().totalConnections).toBe(0));
    expect(onDisconnect).toHaveBeenCalledTimes(1);
    expect(onDisconnect).toHaveBeenCalledWith(connection);
    expect(server.getProtectionStats().trackedConnections).toBe(0);

    connect();
    await vi.waitFor(() => expect(server.getStats().totalConnections).toBe(1));
  } finally {
    for (const client of clients) client.destroy();
    await server.stop();
  }
});
