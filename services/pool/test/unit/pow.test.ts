import { PoW } from 'kaspa-wasm';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { PowValidator } from '../../src/stratum/pow';

describe('PowValidator share difficulty', () => {
  const difficulty = 512;
  const shareTarget = 0xffffn << 199n; // Stratum difficulty 1 target divided by 512
  const prePoWHash = '01'.repeat(32);

  afterEach(() => vi.restoreAllMocks());

  it.each([
    { hash: shareTarget, meetsNetworkTarget: false, valid: true },
    { hash: shareTarget + 1n, meetsNetworkTarget: false, valid: false },
    { hash: shareTarget + 1n, meetsNetworkTarget: true, valid: false },
    { hash: shareTarget - 1n, meetsNetworkTarget: true, valid: true },
  ])(
    'returns valid=$valid and isBlock=$meetsNetworkTarget for hash $hash',
    ({ hash, meetsNetworkTarget, valid }) => {
      const bits = meetsNetworkTarget ? 0x207fffff : 0x1a7fff80;
      const pow = PoW.fromRaw(prePoWHash, 0n, bits);
      vi.spyOn(pow, 'checkWork').mockReturnValue([meetsNetworkTarget, hash]);
      vi.spyOn(PoW, 'fromRaw').mockReturnValue(pow);

      try {
        const result = new PowValidator().validateShare(prePoWHash, 0, bits, 0n, difficulty);

        expect(result).toMatchObject({ valid, isBlock: meetsNetworkTarget });
      } finally {
        pow.free();
      }
    }
  );
});
