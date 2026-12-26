/**
 * Redis Rate Limiter
 *
 * IP-based rate limiting for multi-instance pool deployments.
 * Tracks share submissions per IP across all instances.
 *
 * Features:
 * - Rate limiting by IP address (not connection ID)
 * - Sliding window using Redis sorted sets
 * - Invalid share percentage tracking
 * - Local fallback for Redis failures
 * - Automatic cleanup via TTL
 */

import { randomBytes } from 'crypto';
import { getRedis, isRedisInitialized } from '../redis';
import logger from '../utils/logger';

// =============================================================================
// TYPES
// =============================================================================

// Admission counts the submission, then verdict records validity without counting it again.
export type ShareRecordPhase = 'all' | 'rate' | 'verdict';

export interface RateLimitResult {
  allowed: boolean;
  totalShares: number;
  invalidShares: number;
  invalidPercent: number;
  limit: number;
}

export interface RateLimitConfig {
  maxSharesPerSecond: number;
  maxInvalidSharesPercent: number;
  windowSeconds?: number;
}

// =============================================================================
// CONSTANTS
// =============================================================================

const RATE_PREFIX = 'rate:';
const DEFAULT_WINDOW_SECONDS = 60;

// =============================================================================
// LOCAL FALLBACK
// =============================================================================

interface LocalRateEntry {
  total: number;
  invalid: number;
  windowStart: number;
}

const localRates = new Map<string, LocalRateEntry>();

function cleanupLocalRates(windowSeconds: number): void {
  const now = Date.now();
  const expiry = windowSeconds * 2 * 1000;

  for (const [ip, entry] of localRates.entries()) {
    if (now - entry.windowStart > expiry) {
      localRates.delete(ip);
    }
  }
}

// =============================================================================
// REDIS RATE LIMITER
// =============================================================================

export class RedisRateLimiter {
  private readonly maxSharesPerSecond: number;
  private readonly maxInvalidSharesPercent: number;
  private readonly windowSeconds: number;

  constructor(config: RateLimitConfig) {
    this.maxSharesPerSecond = config.maxSharesPerSecond;
    this.maxInvalidSharesPercent = config.maxInvalidSharesPercent;
    this.windowSeconds = config.windowSeconds ?? DEFAULT_WINDOW_SECONDS;
  }

  /**
   * Record a share and check rate limit
   * Rate limiting is per IP address (not per connection)
   */
  async recordShare(ip: string, isValid: boolean, phase: ShareRecordPhase = 'all'): Promise<RateLimitResult> {
    const maxShares = this.maxSharesPerSecond * this.windowSeconds;

    // Try Redis first
    if (isRedisInitialized()) {
      try {
        return await this.recordShareRedis(ip, isValid, maxShares, phase);
      } catch (error) {
        logger.warn(`Redis rate limit failed, using local: ${String(error)}`);
      }
    }

    // Local fallback
    return this.recordShareLocal(ip, isValid, maxShares, phase);
  }

  private async recordShareRedis(
    ip: string,
    isValid: boolean,
    maxShares: number,
    phase: ShareRecordPhase
  ): Promise<RateLimitResult> {
    const redis = getRedis();
    const now = Date.now();
    const windowStart = now - this.windowSeconds * 1000;

    const totalKey = `${RATE_PREFIX}${ip}:total`;
    const invalidKey = `${RATE_PREFIX}${ip}:invalid`;

    // Generate unique share ID (cryptographically secure)
    const shareId = `${String(now)}:${randomBytes(3).toString('hex')}`;

    // Use multi for atomic operations
    const multi = redis.multi();

    // Remove old entries outside window
    multi.zRemRangeByScore(totalKey, '-inf', windowStart);
    multi.zRemRangeByScore(invalidKey, '-inf', windowStart);

    // Add current share
    if (phase !== 'verdict') multi.zAdd(totalKey, { score: now, value: shareId });
    if (phase !== 'rate' && !isValid) {
      multi.zAdd(invalidKey, { score: now, value: shareId });
    }

    // Set TTL
    const ttl = this.windowSeconds + 10;
    multi.expire(totalKey, ttl);
    multi.expire(invalidKey, ttl);

    // Get counts
    multi.zCard(totalKey);
    multi.zCard(invalidKey);

    // Run pipeline
    const results = await multi.execAsPipeline();

    // Results array: last two are zCard results
    const resultsArray = results ?? [];
    const totalShares = (resultsArray[resultsArray.length - 2] as number) ?? 0;
    const invalidShares = (resultsArray[resultsArray.length - 1] as number) ?? 0;
    const invalidPercent = totalShares > 0 ? (invalidShares / totalShares) * 100 : 0;

    const allowed = totalShares <= maxShares && invalidPercent <= this.maxInvalidSharesPercent;

    return {
      allowed,
      totalShares,
      invalidShares,
      invalidPercent,
      limit: maxShares,
    };
  }

  private recordShareLocal(
    ip: string,
    isValid: boolean,
    maxShares: number,
    phase: ShareRecordPhase
  ): RateLimitResult {
    const now = Date.now();
    let entry = localRates.get(ip);

    // Reset window if expired
    if (!entry || now - entry.windowStart > this.windowSeconds * 1000) {
      entry = { total: 0, invalid: 0, windowStart: now };
      localRates.set(ip, entry);
    }

    if (phase !== 'verdict') entry.total++;
    if (phase !== 'rate' && !isValid) {
      entry.invalid++;
    }

    const invalidPercent = entry.total > 0 ? (entry.invalid / entry.total) * 100 : 0;
    const allowed = entry.total <= maxShares && invalidPercent <= this.maxInvalidSharesPercent;

    // Periodic cleanup
    if (Math.random() < 0.01) {
      cleanupLocalRates(this.windowSeconds);
    }

    return {
      allowed,
      totalShares: entry.total,
      invalidShares: entry.invalid,
      invalidPercent,
      limit: maxShares,
    };
  }

  /**
   * Get current stats for an IP
   */
  async getStats(ip: string): Promise<{
    totalShares: number;
    invalidShares: number;
    invalidPercent: number;
  }> {
    if (!isRedisInitialized()) {
      const entry = localRates.get(ip);
      if (!entry) {
        return { totalShares: 0, invalidShares: 0, invalidPercent: 0 };
      }
      const invalidPercent = entry.total > 0 ? (entry.invalid / entry.total) * 100 : 0;
      return {
        totalShares: entry.total,
        invalidShares: entry.invalid,
        invalidPercent,
      };
    }

    try {
      const redis = getRedis();
      const now = Date.now();
      const windowStart = now - this.windowSeconds * 1000;

      const totalShares = await redis.zCount(
        `${RATE_PREFIX}${ip}:total`,
        windowStart,
        '+inf'
      );
      const invalidShares = await redis.zCount(
        `${RATE_PREFIX}${ip}:invalid`,
        windowStart,
        '+inf'
      );
      const invalidPercent = totalShares > 0 ? (invalidShares / totalShares) * 100 : 0;

      return { totalShares, invalidShares, invalidPercent };
    } catch (error) {
      logger.warn(`Redis getStats failed: ${String(error)}`);
      return { totalShares: 0, invalidShares: 0, invalidPercent: 0 };
    }
  }

  /**
   * Clear rate limit data for an IP (for testing or admin)
   */
  async clearIP(ip: string): Promise<void> {
    localRates.delete(ip);

    if (!isRedisInitialized()) return;

    try {
      const redis = getRedis();
      await redis.del(`${RATE_PREFIX}${ip}:total`);
      await redis.del(`${RATE_PREFIX}${ip}:invalid`);
    } catch (error) {
      logger.warn(`Redis clearIP failed: ${String(error)}`);
    }
  }

  /**
   * Get limiter statistics
   */
  getLimiterStats(): {
    localCacheSize: number;
    maxSharesPerSecond: number;
    maxInvalidSharesPercent: number;
    windowSeconds: number;
  } {
    return {
      localCacheSize: localRates.size,
      maxSharesPerSecond: this.maxSharesPerSecond,
      maxInvalidSharesPercent: this.maxInvalidSharesPercent,
      windowSeconds: this.windowSeconds,
    };
  }

  /**
   * Clear local cache (for testing)
   */
  clearLocalCache(): void {
    localRates.clear();
  }
}
