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
 * Реализация: TypeScript через @noble/curves (secp256k1)
 * Статус: ✅ PRODUCTION READY
 *
 * Модули:
 * - address.ts: Парсинг и валидация stealth адресов (qs1/qstest1)
 * - output.ts:  Создание ephemeral outputs (ECDH, view tag, destination)
 * - derive.ts:  Деривация ключей (receiver side)
 * - repository.ts: Prisma операции с БД
 *
 * WASM оптимизация:
 * - Rust крейт готов: crypto/stealth/ (100% реализован)
 * - НО пока не экспортируется в kaspa-wasm
 * - Решение: TypeScript достаточен для текущих нагрузок
 * - См. src/wasm/index.ts для плана интеграции когда понадобится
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
  markPayoutsBroadcasting,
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
