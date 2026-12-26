/**
 * Share Validation Module
 *
 * Validates share submissions against mining targets using real kHeavyHash PoW.
 * Uses kaspa-wasm for actual PoW computation.
 * Supports multi-instance mode via Redis job cache.
 */

import { PowValidator, type ShareValidationResult } from './pow';
import { getErrorMessage } from '../utils/errors';
import logger from '../utils/logger';
import { redisJobCache, createJobInfo, type JobInfo as RedisJobInfo } from './redis-job-cache';
import { getInstanceId, isInstanceIdInitialized } from '../instance-identity';
import { poolMetrics } from '../monitoring/metrics';

export interface ShareSubmission {
  jobId: string;
  nonce: string;
  extranonce2: string;
  timestamp: string;
  extranonce1?: string;
}

export interface ShareResult {
  valid: boolean;
  isBlock: boolean;
  hash?: string;
  hashValue?: bigint;
  error?: string;
}

export interface JobInfo {
  prePoWHash: string;
  bits: number;
  timestamp: bigint;
  isStale: boolean;
}

export class ShareValidator {
  private jobCache = new Map<string, JobInfo>();
  private readonly maxJobs = 100;
  private readonly powValidator = new PowValidator();
  private multiInstanceEnabled = false;

  /**
   * Enable multi-instance mode (Redis job cache)
   */
  enableMultiInstance(): void {
    this.multiInstanceEnabled = true;
    logger.info('ShareValidator: Multi-instance mode enabled');
  }

  /**
   * Register a job for validation
   */
  registerJob(jobId: string, info: JobInfo): void {
    this.jobCache.set(jobId, info);

    // Sync to Redis for multi-instance with retry
    if (this.multiInstanceEnabled && isInstanceIdInitialized()) {
      const redisInfo = createJobInfo(info.prePoWHash, info.bits, info.timestamp);
      this.syncJobToRedisWithRetry(jobId, redisInfo, 3).catch((error: unknown) => {
        logger.error(`Redis job sync failed after retries (jobId: ${jobId}): ${String(error)}`);
        poolMetrics.crossInstanceJobLookups.inc({ result: 'sync_failed' });
      });
    }

    // Cleanup old jobs (FIFO)
    if (this.jobCache.size > this.maxJobs) {
      const keysToDelete: string[] = [];
      let count = 0;
      const deleteCount = this.jobCache.size - this.maxJobs;

      for (const key of this.jobCache.keys()) {
        if (count >= deleteCount) break;
        keysToDelete.push(key);
        count++;
      }

      for (const key of keysToDelete) {
        this.jobCache.delete(key);
      }
    }
  }

  /**
   * Get a registered job (sync - local cache only)
   */
  getJob(jobId: string): JobInfo | undefined {
    return this.jobCache.get(jobId);
  }

  /**
   * Get a registered job (async - includes Redis lookup for multi-instance)
   */
  async getJobAsync(jobId: string): Promise<JobInfo | undefined> {
    // Check local cache first
    const local = this.jobCache.get(jobId);
    if (local) return local;

    // Try Redis for multi-instance
    if (this.multiInstanceEnabled) {
      try {
        const redisJob = await redisJobCache.getJob(jobId);
        if (redisJob) {
          // Convert RedisJobInfo to JobInfo and cache locally
          const jobInfo: JobInfo = {
            prePoWHash: redisJob.prePoWHash,
            bits: redisJob.bits,
            timestamp: redisJob.timestamp,
            isStale: redisJob.isStale,
          };
          this.jobCache.set(jobId, jobInfo);
          poolMetrics.crossInstanceJobLookups.inc({ result: 'hit' });
          logger.debug(`Job ${jobId} fetched from Redis (instance: ${redisJob.instanceId})`);
          return jobInfo;
        }
        poolMetrics.crossInstanceJobLookups.inc({ result: 'miss' });
      } catch (error) {
        poolMetrics.crossInstanceJobLookups.inc({ result: 'error' });
        logger.warn(`Redis job lookup failed: ${String(error)}`);
      }
    }

    return undefined;
  }

  /**
   * Validate a share submission using real kHeavyHash PoW
   */
  validateShare(
    submission: ShareSubmission,
    minerDifficulty: number
  ): ShareResult {
    // Get job info
    const job = this.jobCache.get(submission.jobId);
    if (!job) {
      return { valid: false, isBlock: false, error: 'Job not found' };
    }

    // Check if job is stale
    if (job.isStale) {
      return { valid: false, isBlock: false, error: 'Stale share' };
    }

    try {
      // Construct full nonce from extranonce components
      const fullNonce = this.constructNonce(submission);

      // Parse timestamp from submission (miner may roll timestamp)
      const timestamp = this.parseTimestamp(submission.timestamp, job.timestamp);

      // Real PoW validation using kHeavyHash
      const result: ShareValidationResult = this.powValidator.validateShare(
        job.prePoWHash,
        timestamp,
        job.bits,
        fullNonce,
        minerDifficulty
      );

      if (!result.valid) {
        return {
          valid: false,
          isBlock: false,
          error: result.error ?? 'Hash above target',
        };
      }

      logger.debug(
        `Share validated (jobId: ${submission.jobId}, isBlock: ${String(result.isBlock)}, hash: ${result.hash.substring(0, 16)}...)`
      );

      return {
        valid: true,
        isBlock: result.isBlock,
        hash: result.hash,
        hashValue: result.hashValue,
      };
    } catch (error) {
      const message = getErrorMessage(error);
      logger.error(`Share validation error: ${message}`);
      return {
        valid: false,
        isBlock: false,
        error: message,
      };
    }
  }

  /**
   * Validate a share submission (async - with Redis lookup for multi-instance)
   * Use this for multi-instance deployments where job may be on different instance
   */
  async validateShareAsync(
    submission: ShareSubmission,
    minerDifficulty: number
  ): Promise<ShareResult> {
    // Get job info (with Redis fallback)
    const job = await this.getJobAsync(submission.jobId);
    if (!job) {
      return { valid: false, isBlock: false, error: 'Job not found' };
    }

    // Check if job is stale
    if (job.isStale) {
      return { valid: false, isBlock: false, error: 'Stale share' };
    }

    try {
      const fullNonce = this.constructNonce(submission);
      const timestamp = this.parseTimestamp(submission.timestamp, job.timestamp);

      const result: ShareValidationResult = this.powValidator.validateShare(
        job.prePoWHash,
        timestamp,
        job.bits,
        fullNonce,
        minerDifficulty
      );

      if (!result.valid) {
        return {
          valid: false,
          isBlock: false,
          error: result.error ?? 'Hash above target',
        };
      }

      logger.debug(
        `Share validated async (jobId: ${submission.jobId}, isBlock: ${String(result.isBlock)})`
      );

      return {
        valid: true,
        isBlock: result.isBlock,
        hash: result.hash,
        hashValue: result.hashValue,
      };
    } catch (error) {
      const message = getErrorMessage(error);
      logger.error(`Share validation error: ${message}`);
      return {
        valid: false,
        isBlock: false,
        error: message,
      };
    }
  }

  /**
   * Mark one job (or all jobs for null) stale in the local validation cache.
   */
  markStaleLocally(jobId: string | null): void {
    if (jobId === null) {
      for (const job of this.jobCache.values()) {
        job.isStale = true;
      }
      return;
    }

    const job = this.jobCache.get(jobId);
    if (job) {
      job.isStale = true;
    }
  }

  /**
   * Mark job as stale (new block found)
   */
  markStale(jobId: string): void {
    this.markStaleLocally(jobId);

    // Sync to Redis for multi-instance (fire-and-forget)
    if (this.multiInstanceEnabled) {
      redisJobCache.markStale(jobId).catch((error: unknown) => {
        logger.warn(`Redis markStale failed: ${String(error)}`);
      });
    }
  }

  /**
   * Mark all jobs as stale
   */
  markAllStale(): void {
    this.markStaleLocally(null);

    // Broadcast to all instances via Redis Pub/Sub (fire-and-forget)
    if (this.multiInstanceEnabled) {
      redisJobCache.markAllStale().catch((error: unknown) => {
        logger.warn(`Redis markAllStale failed: ${String(error)}`);
      });
    }
  }

  /**
   * Sync job to Redis with retry logic
   */
  private async syncJobToRedisWithRetry(
    jobId: string,
    info: RedisJobInfo,
    maxRetries: number
  ): Promise<void> {
    let lastError: unknown;
    for (let attempt = 1; attempt <= maxRetries; attempt++) {
      try {
        await redisJobCache.setJob(jobId, info);
        if (attempt > 1) {
          logger.debug(`Redis job sync succeeded on attempt ${attempt} (jobId: ${jobId})`);
        }
        return;
      } catch (error) {
        lastError = error;
        if (attempt < maxRetries) {
          // Exponential backoff: 50ms, 100ms, 200ms
          const delay = 50 * Math.pow(2, attempt - 1);
          await new Promise((resolve) => setTimeout(resolve, delay));
        }
      }
    }
    throw lastError;
  }

  /**
   * Get PoW validator for external use (e.g., computing prePoWHash)
   */
  getPowValidator(): PowValidator {
    return this.powValidator;
  }

  /**
   * Construct full 64-bit nonce from Stratum components.
   *
   * Kaspa Stratum nonce format:
   * - extranonce1: Pool-assigned prefix (usually 4 bytes)
   * - extranonce2: Miner-generated (usually 4 bytes)
   * - nonce: Direct miner nonce (may overlap or extend)
   *
   * Different pools use different schemes. We support:
   * 1. Full nonce in 'nonce' field (extranonce1/2 ignored)
   * 2. Combined: extranonce1 + extranonce2 as prefix to nonce
   */
  private constructNonce(submission: ShareSubmission): bigint {
    // Primary: Use nonce directly if it's a full 64-bit value (16 hex chars)
    if (submission.nonce.length >= 16) {
      return BigInt('0x' + submission.nonce.slice(0, 16));
    }

    // Combined mode: extranonce1 + extranonce2 + nonce
    let combined = '';

    if (submission.extranonce1) {
      combined += submission.extranonce1;
    }

    combined += submission.extranonce2;
    combined += submission.nonce;

    // Pad or truncate to 16 hex chars (64 bits)
    if (combined.length < 16) {
      combined = combined.padStart(16, '0');
    } else if (combined.length > 16) {
      combined = combined.slice(0, 16);
    }

    return BigInt('0x' + combined);
  }

  /**
   * Parse timestamp from submission (delegates to exported function).
   */
  private parseTimestamp(submittedTs: string, jobTimestamp: bigint): number {
    return parseTimestamp(submittedTs, jobTimestamp);
  }
}

/**
 * Parse timestamp from Stratum submission.
 *
 * Miner may roll timestamp within allowed range.
 * Returns timestamp in milliseconds for PoW validation.
 *
 * Note: Timestamps are sent as decimal strings by most miners.
 * Only parse as hex if explicitly prefixed with 0x or contains a-f letters.
 *
 * @param submittedTs - Timestamp string from miner
 * @param jobTimestamp - Original job timestamp as fallback
 * @returns Parsed timestamp as number
 */
export function parseTimestamp(submittedTs: string, jobTimestamp: bigint): number {
  // First: explicit hex with 0x prefix
  if (submittedTs.startsWith('0x')) {
    const parsed = parseInt(submittedTs, 16);
    if (!isNaN(parsed)) {
      return parsed;
    }
  }

  // Second: hex without prefix (if contains a-f letters)
  // Must check BEFORE decimal because parseInt('1a2b', 10) = 1 (partial parse)
  if (/[a-fA-F]/.test(submittedTs)) {
    const hexParsed = parseInt(submittedTs, 16);
    if (!isNaN(hexParsed)) {
      return hexParsed;
    }
  }

  // Third: decimal (most common for Kaspa timestamps)
  const decimalParsed = parseInt(submittedTs, 10);
  if (!isNaN(decimalParsed)) {
    return decimalParsed;
  }

  // Fallback to job timestamp
  return Number(jobTimestamp);
}
