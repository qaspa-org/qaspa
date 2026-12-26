/**
 * WASM SDK wrapper for qaspa-pool
 *
 * This module provides the interface to kaspa-wasm SDK.
 *
 * =============================================================================
 * STEALTH ADDRESS WASM STATUS (Research completed 2024-12)
 * =============================================================================
 *
 * CURRENT STATE:
 * - Stealth cryptography is implemented in pure TypeScript with @noble/curves
 * - The implementation is in src/stealth/ (address.ts, output.ts, derive.ts)
 * - All operations WORK: createStealthOutput, deriveSharedSecret, etc.
 *
 * RUST CRATE STATUS:
 * - crypto/stealth/ - the Rust crate is 100% ready (sender.rs, receiver.rs, keys.rs)
 * - BUT: wasm-bindgen is NOT added to the dependencies
 * - BUT: the wasm feature is declared in Cargo.toml but empty
 * - BUT: kaspa-stealth is NOT exported in wasm/src/lib.rs
 *
 * WHY WE DO NOT DO THE WASM INTEGRATION NOW:
 * 1. The TypeScript implementation with @noble/curves WORKS and is production-ready
 * 2. The noble libraries are audited and widely used
 * 3. Stealth operations are RARE (only for payouts, once every few minutes)
 * 4. A 10x speed difference does not matter for such rare operations
 * 5. Adding WASM complicates the build and risks breaking kaspa-wasm
 *
 * WHEN WASM MAKES SENSE:
 * - If the pool processes thousands of payouts per second
 * - If stealth operations become a performance problem
 * - If constant-time guarantees are needed (protection from side-channel attacks)
 *
 * INTEGRATION PLAN (when needed):
 * 1. Add wasm-bindgen to crypto/stealth/Cargo.toml
 * 2. Create crypto/stealth/src/wasm/mod.rs with bindings
 * 3. Add kaspa-stealth to wasm/Cargo.toml
 * 4. Export it in wasm/src/lib.rs
 * 5. Rebuild: wasm-pack build --target nodejs
 * 6. Update the imports in this file
 *
 * (The detailed plan was a local file and is not in this repository.)
 * =============================================================================
 */

// Re-export stealth address functionality (pure TypeScript implementation)
export {
  isStealthAddress,
  parseStealthAddress,
  tryParseStealthAddress,
  encodeStealthAddress,
  validateStealthAddress,
  validateMinerAddress,
  getNetworkFromAddress,
  getPrefixForNetwork,
  STEALTH_ADDRESS_SIZE,
  MAINNET_PREFIX,
  TESTNET_PREFIX,
  StealthAddressError,
  type StealthAddress,
  type StealthPrefix,
  type StealthValidationResult,
  type NetworkType,
} from '../stealth/address';

/**
 * Ephemeral output for stealth payment
 *
 * NOTE: This interface duplicates EphemeralOutput from src/stealth/output.ts
 * Kept for backward compatibility. Import from '../stealth' instead.
 *
 * @deprecated Import from '../stealth' directly
 */
export interface EphemeralOutput {
  /** 33 bytes compressed ephemeral public key */
  ephemeralPubkey: Uint8Array;
  /** View tag for fast scanning (1 byte) */
  viewTag: number;
  /** 32 bytes destination public key */
  destinationPubkey: Uint8Array;
}

/**
 * Initialize WASM module
 * Currently a no-op since stealth is implemented in pure TypeScript
 * Will be needed when kaspa-wasm is integrated
 */
export async function initWasm(): Promise<void> {
  // No initialization needed for pure TypeScript implementation
  // When kaspa-wasm is available:
  // if (typeof kaspaWasm.init === 'function') {
  //   await kaspaWasm.init();
  // }
}

/**
 * Create ephemeral output for stealth payment (WASM version - NOT USED)
 *
 * STATUS: this stub function is NOT NEEDED.
 *
 * The working implementation is in src/stealth/output.ts:
 * - createStealthOutput() - creates a full output with an amount
 * - createEphemeralOutput() - creates the ephemeral data
 *
 * Import directly:
 * ```typescript
 * import { createStealthOutput } from '../stealth';
 * ```
 *
 * A WASM version will be added only if:
 * - Performance becomes a problem (thousands of payouts/s)
 * - A constant-time guarantee is required (side-channel protection)
 *
 * @deprecated DO NOT USE. Import from '../stealth' directly.
 */
export function createStealthOutput(_stealthAddress: unknown): EphemeralOutput {
  throw new Error(
    'This stub function is not needed. ' +
      'Import from "../stealth": ' +
      'import { createStealthOutput } from "../stealth";'
  );
}

/**
 * Derive one-time address from stealth address (WASM version - NOT USED)
 *
 * STATUS: this stub function is NOT NEEDED.
 *
 * The working implementation is in src/stealth/derive.ts:
 * - deriveDestination() - derives the destination pubkey
 * - deriveSharedSecret() - ECDH shared secret
 * - deriveSpendingKey() - key for spending (receiver side)
 *
 * Import directly:
 * ```typescript
 * import { deriveDestination, deriveSharedSecret } from '../stealth';
 * ```
 *
 * @deprecated DO NOT USE. Import from '../stealth' directly.
 */
export function deriveOneTimeAddress(
  _scanPubkey: Uint8Array,
  _spendPubkey: Uint8Array,
  _ephemeralPrivkey: Uint8Array
): Uint8Array {
  throw new Error(
    'This stub function is not needed. ' +
      'Import from "../stealth": ' +
      'import { deriveDestination } from "../stealth";'
  );
}
