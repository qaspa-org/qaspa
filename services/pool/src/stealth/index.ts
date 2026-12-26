/**
 * Stealth addresses module for Qaspa Pool
 *
 * Stealth addresses provide payment privacy by allowing recipients
 * to generate one-time addresses that only they can spend from.
 *
 * Address format:
 * - Mainnet: qs1... (prefix 'qs')
 * - Testnet: qstest1... (prefix 'qstest')
 *
 * Structure (64 bytes):
 * - scan_pubkey (32 bytes): For view-tag optimization
 * - spend_pubkey (32 bytes): For deriving one-time addresses
 *
 * =============================================================================
 * IMPLEMENTATION STATUS
 * =============================================================================
 *
 * Implementation: TypeScript with @noble/curves (secp256k1)
 * Status: ✅ PRODUCTION READY
 *
 * Modules:
 * - address.ts: parsing and validation of stealth addresses (qs1/qstest1)
 * - output.ts:  creation of ephemeral outputs (ECDH, view tag, destination)
 * - derive.ts:  key derivation (receiver side)
 * - repository.ts: Prisma database operations
 *
 * WASM optimisation:
 * - The Rust crate is ready: crypto/stealth/ (100% implemented)
 * - BUT it is not exported to kaspa-wasm yet
 * - Decision: TypeScript is enough for the current load
 * - See src/wasm/index.ts for the integration plan when it is needed
 * =============================================================================
 */

// Address parsing and validation
export {
  // Core functions
  isStealthAddress,
  parseStealthAddress,
  tryParseStealthAddress,
  encodeStealthAddress,
  validateStealthAddress,
  validateMinerAddress,
  getNetworkFromAddress,
  getPrefixForNetwork,

  // Constants
  STEALTH_ADDRESS_SIZE,
  MAINNET_PREFIX,
  TESTNET_PREFIX,

  // Error class
  StealthAddressError,

  // Types
  type StealthAddress,
  type StealthPrefix,
  type StealthValidationResult,
  type NetworkType,
} from './address';

// Stealth output creation
export {
  createStealthOutput,
  createStealthOutputBatch,
  createEphemeralOutput,
  buildStealthScript,
  validateEphemeralOutput,
  parseEphemeralFromScript,
  STEALTH_SCRIPT_VERSION,
  type EphemeralOutput,
  type ScriptPublicKey,
  type StealthOutput,
} from './output';

// Recipient-side derivation and verification
export {
  deriveSharedSecret,
  computeViewTag,
  deriveDestination,
  deriveSpendingKey,
  verifyStealthPayment,
  getPublicKey,
  generateKeypair,
  type StealthVerificationResult,
} from './derive';

// Database repository
export {
  // Initialization
  initStealthRepository,
  getStealthPrefix,

  // Miner operations
  upsertStealthMiner,
  upsertRegularMiner,
  getStealthMiner,
  getStealthMinersWithBalance,
  updateMinerBalance,
  batchUpdateMinerBalances,

  // Payout operations
  createStealthPayout,
  markPayoutBroadcasting,
  confirmStealthPayout,
  failStealthPayout,
  getPendingStealthPayouts,
  getBroadcastingPayouts,
  getStealthPayout,
  resetFailedPayouts,
  getPayoutStats,

  // Types
  type StealthMiner,
  type StealthPayoutRecord,
  type StealthPayoutStatus,
  type MinerBalanceUpdate,
} from './repository';
