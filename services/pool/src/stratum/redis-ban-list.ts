/**
 * Redis Ban List
 *
 * Shared ban list for multi-instance pool deployments.
 * Banned IPs are synchronized across all instances via Redis.
 *
 * Features:
 * - Cross-instance ban enforcement
 * - Local cache for fast lookups
 * - Automatic expiration via Redis TTL
 * - Retained local bans are enforced even when Redis is unavailable
 */

import { getRedis, isRedisInitialized } from '../redis';
import { getInstanceId } from '../instance-identity';
import logger from '../utils/logger';

// =============================================================================
// TYPES
// =============================================================================

export interface BanEntry {
  reason: string;
  bannedAt: number;
  expiresAt: number;
  bannedBy: string;
}

// =============================================================================
// CONSTANTS
// =============================================================================

const BAN_PREFIX = 'ban:';

// =============================================================================
// LOCAL CACHE
// =============================================================================

const localBanCache = new Map<string, BanEntry>();

// =============================================================================
// REDIS BAN LIST
// =============================================================================

export class RedisBanList {
  /**
   * Ban an IP address
   */
  async ban(ip: string, reason: string, durationMs: number): Promise<void> {
    const now = Date.now();
    const entry: BanEntry = {
      reason,
      bannedAt: now,
      expiresAt: now + durationMs,
      bannedBy: getInstanceId(),
    };

    // Always cache locally
    localBanCache.set(ip, entry);

    if (!isRedisInitialized()) {
      logger.warn('Redis not initialized, ban stored locally only');
      return;
    }

    try {
      const redis = getRedis();
      const key = BAN_PREFIX + ip;

      await redis.hSet(key, {
        reason,
        bannedAt: String(now),
        expiresAt: String(entry.expiresAt),
        bannedBy: entry.bannedBy,
      });

      // TTL slightly longer than ban duration for cleanup
      const ttlSeconds = Math.ceil(durationMs / 1000) + 60;
      await redis.expire(key, ttlSeconds);

      logger.info(`IP ${ip} banned for ${String(durationMs)}ms: ${reason}`);
    } catch (error) {
      logger.warn(`Redis ban failed, using local cache: ${String(error)}`);
    }
  }

  /**
   * Check if IP is banned (local cache first, then Redis).
   * Rejects if Redis cannot confirm the ban status and no active cached ban exists.
   */
  async isBanned(ip: string): Promise<boolean> {
    // Check local cache first (fast path)
    const localBan = localBanCache.get(ip);
    if (localBan) {
      if (Date.now() < localBan.expiresAt) {
        return true;
      }
      // Expired locally, remove
      localBanCache.delete(ip);
    }

    if (!isRedisInitialized()) {
      throw new Error('Redis not ready for shared ban lookup');
    }

    const redis = getRedis();
    const key = BAN_PREFIX + ip;
    const data = await redis.hGetAll(key);

    if (!data.expiresAt) {
      return false;
    }

    const expiresAt = parseInt(data.expiresAt, 10);
    if (Date.now() >= expiresAt) {
      // Expired, clean up
      await redis.del(key);
      return false;
    }

    // Cache locally for fast subsequent checks
    localBanCache.set(ip, {
      reason: data.reason,
      bannedAt: parseInt(data.bannedAt, 10),
      expiresAt,
      bannedBy: data.bannedBy,
    });

    return true;
  }

  /**
   * Unban an IP
   */
  async unban(ip: string): Promise<boolean> {
    localBanCache.delete(ip);

    if (!isRedisInitialized()) {
      return true;
    }

    try {
      const redis = getRedis();
      const deleted = await redis.del(BAN_PREFIX + ip);
      if (deleted > 0) {
        logger.info(`IP ${ip} unbanned`);
      }
      return deleted > 0;
    } catch (error) {
      logger.warn(`Redis unban failed: ${String(error)}`);
      return false;
    }
  }

  /**
   * Get ban info (for admin API)
   */
  async getBanInfo(ip: string): Promise<BanEntry | null> {
    // Check local first
    const local = localBanCache.get(ip);
    if (local && Date.now() < local.expiresAt) {
      return local;
    }

    if (!isRedisInitialized()) {
      return null;
    }

    try {
      const redis = getRedis();
      const data = await redis.hGetAll(BAN_PREFIX + ip);

      if (!data.reason) {
        return null;
      }

      return {
        reason: data.reason,
        bannedAt: parseInt(data.bannedAt, 10),
        expiresAt: parseInt(data.expiresAt, 10),
        bannedBy: data.bannedBy,
      };
    } catch (error) {
      logger.warn(`Redis getBanInfo failed: ${String(error)}`);
      return null;
    }
  }

  /**
   * Get all banned IPs (for admin API)
   * Warning: Uses SCAN, may be slow with many bans
   */
  async getAllBanned(): Promise<Map<string, BanEntry>> {
    const result = new Map<string, BanEntry>();

    // Add local bans first
    const now = Date.now();
    for (const [ip, entry] of localBanCache.entries()) {
      if (now < entry.expiresAt) {
        result.set(ip, entry);
      }
    }

    if (!isRedisInitialized()) {
      return result;
    }

    try {
      const redis = getRedis();
      let cursor = 0;

      do {
        const scanResult = await redis.scan(cursor, {
          MATCH: BAN_PREFIX + '*',
          COUNT: 100,
        });

        cursor = scanResult.cursor;

        for (const key of scanResult.keys) {
          const ip = key.replace(BAN_PREFIX, '');
          if (!result.has(ip)) {
            const info = await this.getBanInfo(ip);
            if (info) {
              result.set(ip, info);
            }
          }
        }
      } while (cursor !== 0);
    } catch (error) {
      logger.warn(`Redis getAllBanned failed: ${String(error)}`);
    }

    return result;
  }

  /**
   * Get statistics
   */
  getStats(): { localCacheSize: number } {
    return {
      localCacheSize: localBanCache.size,
    };
  }

  /**
   * Clear local cache (for testing)
   */
  clearLocalCache(): void {
    localBanCache.clear();
  }
}

// =============================================================================
// SINGLETON
// =============================================================================

export const redisBanList = new RedisBanList();
