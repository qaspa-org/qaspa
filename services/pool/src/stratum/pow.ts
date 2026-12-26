/**
 * PoW Validation Module
 *
 * Wrapper over kaspa-wasm PoW for share validation.
 * Uses kHeavyHash algorithm (cSHAKE256 + matrix multiplication).
 *
 * Stratum flow:
 * 1. Pool sends job with prePoWHash, timestamp, bits
 * 2. Miner finds nonce that produces low hash
 * 3. Pool validates: hash <= minerTarget (share) and hash <= networkTarget (block)
 */

import { PoW, Header, calculateTarget, type IRawHeader } from 'kaspa-wasm';
import { getErrorMessage } from '../utils/errors';
import logger from '../utils/logger';

/**
 * Result of share validation
 */
export interface ShareValidationResult {
  /** Share meets miner difficulty */
  valid: boolean;
  /** Share meets network difficulty (block found!) */
  isBlock: boolean;
  /** Hash as hex string (64 chars) */
  hash: string;
  /** Hash as bigint for comparison */
  hashValue?: bigint;
  /** Error message if validation failed */
  error?: string;
}

/**
 * PoW validator using qaspa WASM kHeavyHash.
 *
 * Kaspa/Qaspa PoW consists of two stages:
 * 1. PowHash: cSHAKE256("ProofOfWorkHash") on header (without nonce/timestamp)
 * 2. KHeavyHash: Matrix multiplication + cSHAKE256("HeavyHash")
 *
 * The matrix is generated deterministically from prePoWHash.
 */
export class PowValidator {
  /**
   * Validate share against miner difficulty.
   *
   * @param prePoWHash - Header hash without nonce/time (hex, 64 chars)
   * @param timestamp - Unix timestamp in milliseconds
   * @param bits - Compact target bits from header
   * @param nonce - Full nonce from miner (bigint)
   * @param minerDifficulty - Miner's assigned difficulty
   * @returns Validation result
   */
  validateShare(
    prePoWHash: string,
    timestamp: number,
    bits: number,
    nonce: bigint,
    minerDifficulty: number
  ): ShareValidationResult {
    try {
      // Validate prePoWHash format
      if (prePoWHash.length !== 64 || !/^[0-9a-fA-F]+$/.test(prePoWHash)) {
        return {
          valid: false,
          isBlock: false,
          hash: '',
          error: `Invalid prePoWHash format: expected 64 hex chars, got ${String(prePoWHash.length)}`,
        };
      }

      // Create PoW state from Stratum template data
      // PoW.fromRaw(prePoWHash, timestamp, targetBits)
      // Note: timestamp must be bigint for WASM
      logger.debug(`PoW validation input: prePoWHash=${prePoWHash.substring(0, 16)}..., timestamp=${String(timestamp)}, bits=${String(bits)}, nonce=${nonce.toString(16)}, minerDiff=${String(minerDifficulty)}`);

      const pow = PoW.fromRaw(prePoWHash, BigInt(timestamp), bits);

      // Check work: returns [meetsNetworkTarget, hashValue as bigint]
      // Note: nonce is already bigint from caller
      const [meetsNetworkTarget, hashBigInt] = pow.checkWork(nonce);

      // Convert hash to hex string for logging
      const hash = hashBigInt.toString(16).padStart(64, '0');
      logger.debug(`PoW result: hash=${hash.substring(0, 16)}..., meetsNetworkTarget=${String(meetsNetworkTarget)}`);

      const minerTarget = calculateTarget(minerDifficulty);

      // Share is valid if hash <= minerTarget
      const meetsShareTarget = hashBigInt <= minerTarget;
      logger.debug(`PoW comparison: hash=${hash.substring(0, 16)}..., target=${minerTarget.toString(16).substring(0, 16)}..., valid=${String(meetsShareTarget)}`);

      return {
        valid: meetsShareTarget,
        isBlock: meetsNetworkTarget,
        hash,
        hashValue: hashBigInt,
      };
    } catch (error) {
      const message = getErrorMessage(error);
      logger.error(`PoW validation error: ${message}`);
      return {
        valid: false,
        isBlock: false,
        hash: '',
        error: message,
      };
    }
  }

  /**
   * Compute prePoWHash from block header object.
   * Used when creating jobs from block templates.
   *
   * Header object must match IRawHeader interface from WASM.
   *
   * @param header - Header object from block template
   * @returns prePoWHash as hex string (64 chars)
   */
  computePrePoWHash(header: IRawHeader): string {
    try {
      // Create WASM Header from raw header object
      const wasmHeader = new Header(header);

      // PoW constructor computes prePoWHash internally
      // Using timestamp=0 since prePoWHash doesn't depend on it
      const pow = new PoW(wasmHeader, 0n);

      return pow.prePoWHash;
    } catch (error) {
      const message = getErrorMessage(error);
      logger.error(`Failed to compute prePoWHash: ${message}`);
      throw error;
    }
  }

  /**
   * Calculate target from difficulty.
   *
   * @param difficulty - Mining difficulty
   * @returns Target as bigint
   */
  difficultyToTarget(difficulty: number): bigint {
    return calculateTarget(difficulty);
  }
}

/**
 * Difficulty 1 target for Kaspa/Qaspa.
 * From: https://github.com/tmrlvi/kaspa-miner/blob/master/src/client/stratum.rs#L36
 *
 * This is 0xffff * 2^208
 */
export const DIFFICULTY_1_TARGET = {
  mantissa: 0xffff,
  exponent: 208,
};

/**
 * Convert compact bits to target bigint.
 *
 * @param bits - Compact target bits from block header
 * @returns Target as bigint
 */
export function bitsToTarget(bits: number): bigint {
  const exponent = bits >> 24;
  const mantissa = bits & 0x007fffff;

  if (exponent <= 3) {
    return BigInt(mantissa) >> BigInt(8 * (3 - exponent));
  }

  return BigInt(mantissa) << BigInt(8 * (exponent - 3));
}
