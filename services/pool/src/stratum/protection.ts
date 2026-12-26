/**
 * Connection Protection Module
 *
 * Rate limiting and ban list management for Stratum connections.
 * Supports multi-instance mode via Redis (ban list + rate limiting).
 */

import logger from '../utils/logger';
import { redisBanList } from './redis-ban-list';
import { RedisRateLimiter, type ShareRecordPhase } from './redis-rate-limiter';
import { poolMetrics } from '../monitoring/metrics';

export interface RateLimitConfig {
  maxSharesPerSecond: number;
  maxInvalidSharesPercent: number;
  banDurationMs: number;
  cleanupIntervalMs: number;
  multiInstanceEnabled?: boolean;
  rateLimitWindowSeconds?: number;
}

export interface BanEntry {
  ip: string;
  reason: string;
  bannedAt: number;
  expiresAt: number;
}

export interface ProtectionStats {
  trackedConnections: number;
  bannedIPs: number;
  bans: BanEntry[];
}

interface ShareHistory {
  connectionId: string;
  ip: string;
  shares: number[];
  invalidShares: number;
  totalShares: number;
}

const DEFAULT_CONFIG: RateLimitConfig = {
  maxSharesPerSecond: 10,
  maxInvalidSharesPercent: 50,
  banDurationMs: 600000, // 10 minutes
  cleanupIntervalMs: 60000, // 1 minute
  multiInstanceEnabled: false,
  rateLimitWindowSeconds: 60,
};

export class ConnectionProtection {
  private shareHistory = new Map<string, ShareHistory>();
  private banList = new Map<string, BanEntry>();
  private readonly config: RateLimitConfig;
  private cleanupTimer: ReturnType<typeof setInterval> | null = null;
  private readonly redisRateLimiter: RedisRateLimiter | null = null;

  constructor(config: Partial<RateLimitConfig> = {}) {
    this.config = { ...DEFAULT_CONFIG, ...config };

    // Initialize Redis rate limiter for multi-instance mode
    if (this.config.multiInstanceEnabled) {
      this.redisRateLimiter = new RedisRateLimiter({
        maxSharesPerSecond: this.config.maxSharesPerSecond,
        maxInvalidSharesPercent: this.config.maxInvalidSharesPercent,
        windowSeconds: this.config.rateLimitWindowSeconds,
      });
      logger.info('ConnectionProtection: Multi-instance mode enabled (Redis rate limiting + ban list)');
    }
  }

  start(): void {
    this.cleanupTimer = setInterval((): void => {
      this.cleanup();
    }, this.config.cleanupIntervalMs);
  }

  stop(): void {
    if (this.cleanupTimer) {
      clearInterval(this.cleanupTimer);
      this.cleanupTimer = null;
    }
  }

  /**
   * Check if IP is banned (sync - uses local cache)
   * For multi-instance, call isBannedAsync for Redis check
   */
  isBanned(ip: string): boolean {
    const ban = this.banList.get(ip);
    if (!ban) return false;

    if (Date.now() > ban.expiresAt) {
      this.banList.delete(ip);
      logger.info(`Ban expired for IP: ${ip}`);
      return false;
    }

    return true;
  }

  /**
   * Check if IP is banned. In multi-instance mode, lookup failures reject so admission fails closed.
   */
  async isBannedAsync(ip: string): Promise<boolean> {
    // Check local cache first (fast path)
    if (this.isBanned(ip)) {
      poolMetrics.redisBanChecks.inc({ source: 'local' });
      return true;
    }

    if (this.config.multiInstanceEnabled) {
      const banned = await redisBanList.isBanned(ip);
      poolMetrics.redisBanChecks.inc({ source: 'redis' });
      return banned;
    }

    return false;
  }

  /**
   * Get ban info
   */
  getBanInfo(ip: string): BanEntry | null {
    return this.banList.get(ip) ?? null;
  }

  /**
   * Manually ban an IP
   */
  ban(ip: string, reason: string, durationMs?: number): void {
    const duration = durationMs ?? this.config.banDurationMs;
    this.banList.set(ip, {
      ip,
      reason,
      bannedAt: Date.now(),
      expiresAt: Date.now() + duration,
    });
    logger.warn(`IP banned: ${ip} (reason: ${reason}, duration: ${String(duration)}ms)`);

    // Sync to Redis for multi-instance (fire-and-forget)
    if (this.config.multiInstanceEnabled) {
      redisBanList.ban(ip, reason, duration).catch((error: unknown) => {
        logger.warn(`Redis ban sync failed: ${String(error)}`);
      });
      poolMetrics.redisBanEvents.inc();
    }
  }

  /**
   * Unban an IP
   */
  unban(ip: string): boolean {
    const existed = this.banList.delete(ip);
    if (existed) {
      logger.info(`IP unbanned: ${ip}`);
    }

    // Sync to Redis for multi-instance (fire-and-forget)
    if (this.config.multiInstanceEnabled) {
      redisBanList.unban(ip).catch((error: unknown) => {
        logger.warn(`Redis unban sync failed: ${String(error)}`);
      });
    }

    return existed;
  }

  /**
   * Record a share submission and check rate limits
   * @returns Error message if rate limited, null if OK
   */
  /**
   * Record share - sync version for single-instance
   * For multi-instance, use recordShareMultiInstance instead
   */
  recordShare(connectionId: string, ip: string, isValid: boolean, phase: ShareRecordPhase = 'all'): string | null {
    // Check if already banned
    if (this.isBanned(ip)) {
      return 'IP is banned';
    }

    const now = Date.now();
    let history = this.shareHistory.get(connectionId);

    if (!history) {
      history = {
        connectionId,
        ip,
        shares: [],
        invalidShares: 0,
        totalShares: 0,
      };
      this.shareHistory.set(connectionId, history);
    }

    // Add share timestamp
    if (phase !== 'verdict') {
      history.shares.push(now);
      history.totalShares++;
    }
    if (phase !== 'rate' && !isValid) {
      history.invalidShares++;
    }

    // Remove shares older than 1 second
    const oneSecondAgo = now - 1000;
    history.shares = history.shares.filter((t) => t > oneSecondAgo);

    // Check rate limit
    if (history.shares.length > this.config.maxSharesPerSecond) {
      this.ban(ip, 'Rate limit exceeded');
      return 'Rate limit exceeded';
    }

    // Check invalid share ratio (need at least 10 shares)
    if (history.totalShares >= 10) {
      const invalidPercent = (history.invalidShares / history.totalShares) * 100;
      if (invalidPercent > this.config.maxInvalidSharesPercent) {
        this.ban(ip, `Too many invalid shares (${invalidPercent.toFixed(1)}%)`);
        return 'Too many invalid shares';
      }
    }

    return null;
  }

  /**
   * Record share with Redis rate limiting (for multi-instance)
   * Blocks until Redis check completes for accurate cross-instance rate limiting
   * @returns Error message if rate limited, null if OK
   */
  async recordShareMultiInstance(
    connectionId: string,
    ip: string,
    isValid: boolean,
    phase: ShareRecordPhase = 'all'
  ): Promise<string | null> {
    // Check if already banned (local first)
    if (this.isBanned(ip)) {
      return 'IP is banned';
    }

    // Redis rate limit check (blocking)
    if (this.redisRateLimiter) {
      try {
        const result = await this.redisRateLimiter.recordShare(ip, isValid, phase);
        poolMetrics.redisRateLimitChecks.inc({ result: result.allowed ? 'allowed' : 'blocked' });

        if (!result.allowed) {
          if (result.invalidPercent > this.config.maxInvalidSharesPercent) {
            this.ban(ip, `Too many invalid shares (${result.invalidPercent.toFixed(1)}%)`);
            return 'Too many invalid shares';
          } else {
            this.ban(ip, 'Rate limit exceeded (cross-instance)');
            return 'Rate limit exceeded';
          }
        }
      } catch (error) {
        // Log but continue with local check (fail-open for availability)
        logger.warn(`Redis rate limit check failed, using local: ${String(error)}`);
        poolMetrics.redisRateLimitChecks.inc({ result: 'error' });
      }
    }

    // Also do local check for this instance
    const now = Date.now();
    let history = this.shareHistory.get(connectionId);

    if (!history) {
      history = {
        connectionId,
        ip,
        shares: [],
        invalidShares: 0,
        totalShares: 0,
      };
      this.shareHistory.set(connectionId, history);
    }

    if (phase !== 'verdict') {
      history.shares.push(now);
      history.totalShares++;
    }
    if (phase !== 'rate' && !isValid) {
      history.invalidShares++;
    }

    // Remove shares older than 1 second
    const oneSecondAgo = now - 1000;
    history.shares = history.shares.filter((t) => t > oneSecondAgo);

    // Check local rate limit
    if (history.shares.length > this.config.maxSharesPerSecond) {
      this.ban(ip, 'Rate limit exceeded');
      return 'Rate limit exceeded';
    }

    // Check invalid share ratio locally (need at least 10 shares)
    if (history.totalShares >= 10) {
      const invalidPercent = (history.invalidShares / history.totalShares) * 100;
      if (invalidPercent > this.config.maxInvalidSharesPercent) {
        this.ban(ip, `Too many invalid shares (${invalidPercent.toFixed(1)}%)`);
        return 'Too many invalid shares';
      }
    }

    return null;
  }

  /**
   * Remove connection from tracking
   */
  removeConnection(connectionId: string): void {
    this.shareHistory.delete(connectionId);
  }

  /**
   * Get protection stats
   */
  getStats(): ProtectionStats {
    return {
      trackedConnections: this.shareHistory.size,
      bannedIPs: this.banList.size,
      bans: Array.from(this.banList.values()),
    };
  }

  private cleanup(): void {
    const now = Date.now();

    // Remove expired bans
    for (const [ip, ban] of this.banList.entries()) {
      if (now > ban.expiresAt) {
        this.banList.delete(ip);
        logger.debug(`Ban expired, removed: ${ip}`);
      }
    }

    // Reset share history for old connections
    const fiveMinutesAgo = now - 300000;
    for (const [connId, history] of this.shareHistory.entries()) {
      const lastShare = history.shares[history.shares.length - 1];
      if (!lastShare || lastShare < fiveMinutesAgo) {
        this.shareHistory.delete(connId);
      }
    }
  }
}
