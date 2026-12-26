import { once } from 'node:events';
import { Socket } from 'node:net';
import { describe, expect, it, vi } from 'vitest';
import { configSchema } from '../../src/config/schema';
import { initInstanceId } from '../../src/instance-identity';
import { StratumConnection } from '../../src/stratum/connection';

const lineLimit = 64 * 1024;

function createConnection() {
  const socket = new Socket();
  const write = vi.spyOn(socket, 'write').mockReturnValue(true);
  const onSubscribe = vi.fn();
  const onDisconnect = vi.fn();
  initInstanceId('ab');
  const config = configSchema.parse({
    network: {},
    database: { url: 'postgres://localhost/test' },
    redis: { url: 'redis://localhost' },
    pool: { address: 'test' },
    stratum: {},
    monitoring: {},
  });
  new StratumConnection('test', socket, config, {
    onSubscribe,
    onAuthorize: vi.fn(),
    onSubmit: vi.fn(),
    onDisconnect,
  });
  return { socket, write, onSubscribe, onDisconnect };
}

describe('Stratum receive framing', () => {
  it('preserves split UTF-8, CRLF, blank lines and batched requests', () => {
    const { socket, write } = createConnection();
    try {
      const payload = Buffer.from('  \r\n{"id":"é","method":"mining.extranonce.subscribe"}\r\n');
      const split = payload.indexOf(0xc3) + 1;
      socket.emit('data', payload.subarray(0, split));
      expect(write).not.toHaveBeenCalled();

      socket.emit('data', Buffer.concat([
        payload.subarray(split),
        Buffer.from('{"id":2,"method":"mining.extranonce.subscribe"}\n'),
      ]));
      expect(write.mock.calls.map(([line]) => JSON.parse(String(line)).id)).toEqual(['é', 2]);
    } finally {
      socket.destroy();
    }
  });

  it('accepts an exact-limit line and applies the limit per line, not per chunk', () => {
    const { socket, onSubscribe } = createConnection();
    try {
      const request = '{"id":1,"method":"mining.subscribe"}';
      const line = request.padEnd(lineLimit, ' ');
      socket.emit('data', Buffer.from(line));
      expect(onSubscribe).not.toHaveBeenCalled();
      expect(socket.destroyed).toBe(false);

      socket.emit('data', Buffer.from(`\n${line}\n${request}\n`));
      expect(onSubscribe).toHaveBeenCalledTimes(3);
      expect(socket.destroyed).toBe(false);
    } finally {
      socket.destroy();
    }
  });

  it.each([false, true])('disconnects on a line over the byte limit (terminated: %s)', async (terminated) => {
    const { socket, onSubscribe, onDisconnect } = createConnection();
    const closed = once(socket, 'close');
    try {
      const request = '{"id":"é","method":"mining.subscribe"}'.padEnd(lineLimit, ' ');
      if (terminated) {
        socket.emit('data', Buffer.from(`${request}\n{"id":2,"method":"mining.subscribe"}\n`));
      } else {
        const line = Buffer.from(request);
        socket.emit('data', line.subarray(0, lineLimit));
        expect(socket.destroyed).toBe(false);
        socket.emit('data', line.subarray(lineLimit));
      }
      expect(socket.destroyed).toBe(true);
      expect(onSubscribe).not.toHaveBeenCalled();
      await closed;
      expect(onDisconnect).toHaveBeenCalledOnce();
    } finally {
      socket.destroy();
    }
  });
});
