import { z } from 'zod';

// =============================================================================
// REWARD STRATEGY TYPES
// =============================================================================

export const RewardStrategyType = z.enum(['PPLNS', 'PPS', 'SOLO']);
export type RewardStrategyType = z.infer<typeof RewardStrategyType>;

// =============================================================================
// REWARDS CONFIGURATION
// =============================================================================

export const rewardsConfigSchema = z.object({
  /** Reward distribution strategy */
  strategy: RewardStrategyType.default('PPLNS'),

  /** Pool fee percentage (0-100) */
  poolFeePercent: z.number().min(0).max(100).default(1),

  /** PPLNS: Number of shares in the window */
  pplnsWindowSize: z.number().int().positive().default(100000),

  /** PPLNS: Minimum shares required before using PPLNS (fallback to SOLO) */
  minSharesForPplns: z.number().int().positive().default(10),

  /** PPS: Fixed payment per share difficulty unit (in sompi) */
  ppsShareValue: z.string().optional(), // BigInt as string
});

export type RewardsConfig = z.infer<typeof rewardsConfigSchema>;

// =============================================================================
// WALLET CONFIGURATION
// =============================================================================

export const walletConfigSchema = z.object({
  /** Private key in hex (development only, use file in production) */
  privateKey: z.string().optional(),

  /** Path to encrypted private key file */
  privateKeyFile: z.string().optional(),

  /** Password for encrypted key file */
  keyPassword: z.string().optional(),

  /** Minimum pool balance to maintain (in sompi) - pause payouts if below */
  minPoolBalance: z.string().default('10000000000'), // 100 QAS

  /** Maximum outputs per transaction */
  maxOutputsPerTx: z.number().int().min(1).max(100).default(50),

  /** Maximum retries for failed transactions */
  maxRetries: z.number().int().min(0).max(10).default(3),

  /** Retry delay in milliseconds */
  retryDelayMs: z.number().int().min(1000).default(5000),
});

export type WalletConfig = z.infer<typeof walletConfigSchema>;

// =============================================================================
// PAYOUT CONFIGURATION
// =============================================================================

export const payoutConfigSchema = z.object({
  /** Minimum balance for payout (in sompi) */
  minPayoutAmount: z.string().default('100000000'), // 1 QAS

  /** Maximum amount per transaction (in sompi) */
  maxAmountPerTx: z.string().default('1000000000000000'), // 10M QAS

  /** Payout processing interval (ms) */
  payoutIntervalMs: z.number().int().min(60000).default(600000), // 10 minutes

  /** Confirmation check interval (ms) */
  confirmationIntervalMs: z.number().int().min(10000).default(60000), // 1 minute

  /** Maximum retries for failed payouts */
  maxRetries: z.number().int().min(0).max(10).default(3),

  /** Legacy setting retained for compatibility. Unresolved submissions do not expire. */
  payoutTimeoutMs: z.number().int().min(300000).default(3600000), // 1 hour
});

export type PayoutConfig = z.infer<typeof payoutConfigSchema>;

// =============================================================================
// BLOCKS CONFIGURATION
// =============================================================================

export const blocksConfigSchema = z.object({
  /** Number of confirmations required before distributing rewards */
  confirmationsRequired: z.number().int().min(1).default(100),

  /** Block status polling interval (ms) */
  pollIntervalMs: z.number().int().min(1000).default(10000),
});

export type BlocksConfig = z.infer<typeof blocksConfigSchema>;

// =============================================================================
// MULTI-INSTANCE CONFIGURATION
// =============================================================================

export const multiInstanceConfigSchema = z.object({
  /** Enable multi-instance mode with Redis shared state */
  enabled: z.boolean().default(false),

  /** Unique instance identifier (auto-generated if not set) */
  instanceId: z.string().optional(),

  /** Job cache TTL in seconds */
  jobCacheTtlSeconds: z.number().int().min(60).default(300),

  /** Distributed lock default TTL in milliseconds */
  lockTtlMs: z.number().int().min(10000).default(60000),

  /** Distributed lock retry count */
  lockRetryCount: z.number().int().min(1).max(20).default(10),

  /** Distributed lock retry delay in milliseconds */
  lockRetryDelayMs: z.number().int().min(50).default(200),

  /** Rate limit window in seconds */
  rateLimitWindowSeconds: z.number().int().min(10).default(60),

  /** Enable Pub/Sub for cross-instance stale notifications */
  pubSubEnabled: z.boolean().default(true),
});

export type MultiInstanceConfig = z.infer<typeof multiInstanceConfigSchema>;

// =============================================================================
// MAIN CONFIGURATION SCHEMA
// =============================================================================

export const configSchema = z.object({
  nodeEnv: z.enum(['development', 'production', 'test']).default('development'),
  logLevel: z.enum(['error', 'warn', 'info', 'debug']).default('info'),

  network: z.object({
    id: z.enum(['mainnet', 'testnet', 'devnet']).default('devnet'),
    grpcUrl: z.string().url().optional(),
    wrpcUrl: z.string().url().optional(),
  }),

  database: z.object({
    url: z.string().url(),
    poolSize: z.number().int().min(1).max(100).default(10),
  }),

  redis: z.object({
    url: z.string().url(),
  }),

  pool: z.object({
    address: z.string().min(1),
    extraData: z.string().default(''),
    feePercent: z.number().min(0).max(100).default(1.0),
    stealthPayoutsEnabled: z.boolean().default(true),
    // Legacy payout configuration (use payoutConfig for new code)
    minPayout: z.string().default('100000000'), // 1 QAS default
    payoutIntervalMs: z.number().int().min(60000).default(3600000), // 1 hour default
    maxPayoutsPerTx: z.number().int().min(1).max(100).default(50),
  }),

  stratum: z.object({
    port: z.number().int().min(1).max(65535).default(3333),
    vardiffPort: z.number().int().min(1).max(65535).default(3334),
    maxConnections: z.number().int().min(1).default(10000),
    initialDifficulty: z.number().min(1).default(512),
    sharesPerMinute: z.number().min(1).default(20),
    maxSharesPerSecond: z.number().min(1).default(10),
    maxInvalidSharesPercent: z.number().min(0).max(100).default(50),
    banDurationMs: z.number().min(0).default(600000),
  }),

  monitoring: z.object({
    port: z.number().int().min(1).max(65535).default(9300),
  }),

  // New configuration sections
  rewards: rewardsConfigSchema.default({}),
  wallet: walletConfigSchema.default({}),
  payout: payoutConfigSchema.default({}),
  blocks: blocksConfigSchema.default({}),
  multiInstance: multiInstanceConfigSchema.default({}),
});

export type Config = z.infer<typeof configSchema>;
