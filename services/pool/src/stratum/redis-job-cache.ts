/**
 * Redis Job Cache
 *
 * Shared job cache for multi-instance pool deployments.
 * Uses Redis for storage and Pub/Sub for stale notifications.
 *
 * Features:
 * - Cross-instance job lookup (miner on instance A, submit on instance B)
 * - Pub/Sub for instant stale notifications across all instances
 * - Local cache can still identify known stale jobs during Redis failures
 * - TTL-based automatic cleanup
 */

import { randomUUID } from 'node:crypto';
import { type RedisClientType } from 'redis';
import { getRedis, isRedisInitialized } from '../redis';
import { getInstanceId } from '../instance-identity';
import logger from '../utils/logger';
import { poolMetrics } from '../monitoring/metrics';

// =============================================================================
// TYPES
// =============================================================================

export interface JobInfo {
  prePoWHash: string;
  bits: number;
  timestamp: bigint;
  isStale: boolean;
  instanceId: string;
}

// =============================================================================
// CONSTANTS
// =============================================================================

const JOB_PREFIX = 'job:';
const JOB_TTL_SECONDS = 300; // 5 minutes
const GENERATION_KEY = 'pool:jobs:generation';
const STALE_CHANNEL = 'pool:jobs:stale';
const MAX_LOCAL_CACHE = 100;

// Capture the generation and write the job together, so a job cannot be
// stamped with a new generation by a delayed write after invalidation.
const STORE_JOB = `
  local generation = redis.call('GET', KEYS[2])
  if not generation then
    generation = ARGV[1]
    redis.call('SET', KEYS[2], generation)
  end
  redis.call('HSET', KEYS[1], 'generation', generation,
    'prePoWHash', ARGV[2], 'bits', ARGV[3], 'timestamp', ARGV[4],
    'isStale', ARGV[5], 'instanceId', ARGV[6], 'ownerKey', KEYS[1])
  redis.call('EXPIRE', KEYS[1], ARGV[7])
  redis.call('COPY', KEYS[1], KEYS[3], 'REPLACE')
`;

// Job managers use local counters, so a shared ID can be overwritten by
// another instance. Keep the issuing instance's copy for its local lookups.
function jobKey(jobId: string, instanceId?: string): string {
  return instanceId === undefined
    ? JOB_PREFIX + jobId
    : 'pool:jobs:owned:' + JSON.stringify([instanceId, jobId]);
}

// =============================================================================
// LOCAL CACHE (fallback)
// =============================================================================

const localCache = new Map<string, JobInfo>();

function cleanupLocalCache(): void {
  if (localCache.size > MAX_LOCAL_CACHE) {
    const keysToDelete = Array.from(localCache.keys()).slice(0, localCache.size - MAX_LOCAL_CACHE);
    for (const key of keysToDelete) {
      localCache.delete(key);
    }
  }
}

// =============================================================================
// REDIS JOB CACHE
// =============================================================================

export class RedisJobCache {
  private subscriber: RedisClientType | null = null;
  private onStaleCallback: ((jobId: string | null) => void) | null = null;
  private isSubscribed = false;

  /**
   * Initialize Pub/Sub subscriber for stale notifications
   */
  async initSubscriber(onStale: (jobId: string | null) => void): Promise<void> {
    if (!isRedisInitialized()) {
      logger.warn('Redis not initialized, Pub/Sub disabled');
      return;
    }

    if (this.isSubscribed) {
      logger.debug('Pub/Sub already subscribed');
      return;
    }

    this.onStaleCallback = onStale;

    try {
      // Create separate connection for subscriber (Redis requirement)
      const redis = getRedis();
      this.subscriber = redis.duplicate() as RedisClientType;
      await this.subscriber.connect();

      await this.subscriber.subscribe(STALE_CHANNEL, (message: string) => {
        if (this.onStaleCallback) {
          // message = 'all' for all jobs, or specific jobId
          const jobId = message === 'all' ? null : message;
          this.handleStaleNotification(jobId);
          this.onStaleCallback(jobId);
        }
      });

      this.isSubscribed = true;
      logger.info('Redis job cache Pub/Sub subscriber initialized');
    } catch (error) {
      logger.error(`Failed to initialize Pub/Sub subscriber: ${String(error)}`);
    }
  }

  /**
   * Store job in Redis
   */
  async setJob(jobId: string, info: JobInfo): Promise<void> {
    // Always store locally as fallback
    localCache.set(jobKey(jobId, info.instanceId), { ...info });
    cleanupLocalCache();

    if (!isRedisInitialized()) {
      return;
    }

    await getRedis().eval(STORE_JOB, {
      keys: [jobKey(jobId, info.instanceId), GENERATION_KEY, jobKey(jobId)],
      arguments: [
        randomUUID(),
        info.prePoWHash,
        String(info.bits),
        info.timestamp.toString(),
        info.isStale ? '1' : '0',
        info.instanceId,
        String(JOB_TTL_SECONDS),
      ],
    });
  }

  /**
   * Get job from Redis (with local fallback)
   */
  async getJob(jobId: string, instanceId?: string): Promise<JobInfo | null> {
    const key = jobKey(jobId, instanceId);
    // Try Redis first
    if (isRedisInitialized()) {
      try {
        const redis = getRedis();
        const [data, generation] = (await redis
          .multi()
          .hGetAll(key)
          .get(GENERATION_KEY)
          .exec()) as [Record<string, string>, string | null];

        if (data.prePoWHash) {
          const job: JobInfo = {
            prePoWHash: data.prePoWHash,
            bits: parseInt(data.bits, 10),
            timestamp: BigInt(data.timestamp),
            // Legacy jobs and jobs whose generation key was evicted are stale.
            isStale: data.isStale === '1' || !generation || data.generation !== generation,
            instanceId: data.instanceId,
          };

          // Update local cache
          localCache.set(key, job);
          cleanupLocalCache();
          poolMetrics.redisJobCacheHits.inc();

          return job;
        }
        poolMetrics.redisJobCacheMisses.inc();
        return null;
      } catch (error) {
        logger.warn(`Redis getJob failed, trying local cache: ${String(error)}`);
        poolMetrics.redisJobCacheFallbacks.inc();
      }
    }

    // Shared invalidation cannot be checked while Redis is unavailable.
    const localJob = localCache.get(key);
    if (localJob?.isStale) {
      poolMetrics.redisJobCacheHits.inc();
    } else {
      poolMetrics.redisJobCacheMisses.inc();
    }
    return localJob?.isStale ? localJob : null;
  }

  /**
   * Mark single job as stale
   */
  async markStale(jobId: string, instanceId?: string): Promise<void> {
    this.handleStaleNotification(jobId);
    if (!isRedisInitialized()) return;

    try {
      const redis = getRedis();
      const keys =
        instanceId === undefined ? [jobKey(jobId)] : [jobKey(jobId), jobKey(jobId, instanceId)];
      await redis.eval(
        `
        local owner = redis.call('HGET', KEYS[1], 'ownerKey')
        if owner and redis.call('EXISTS', owner) == 1 then
          redis.call('HSET', owner, 'isStale', '1')
        end
        for _, key in ipairs(KEYS) do
          if redis.call('EXISTS', key) == 1 then
            redis.call('HSET', key, 'isStale', '1')
          end
        end
      `,
        { keys }
      );
      await redis.publish(STALE_CHANNEL, jobId);
    } catch (error) {
      logger.warn(`Redis markStale failed: ${String(error)}`);
    }
  }

  /**
   * Mark ALL jobs as stale (new block found)
   * Rotate the shared generation before notifying local caches.
   */
  async markAllStale(): Promise<void> {
    // Mark all local jobs stale immediately
    for (const job of localCache.values()) {
      job.isStale = true;
    }

    // Queue the write immediately, before a replacement job can be registered.
    // The Redis client queues commands during reconnects.
    const redis = getRedis();
    await redis.set(GENERATION_KEY, randomUUID());

    // Retry only the notification; rotating again could stale replacement jobs.
    const maxRetries = 3;
    let lastError: unknown;

    for (let attempt = 1; attempt <= maxRetries; attempt++) {
      try {
        await redis.publish(STALE_CHANNEL, 'all');
        poolMetrics.redisPubSubMessages.inc({ channel: 'stale' });
        logger.debug('Published stale notification to all instances');
        return;
      } catch (error) {
        lastError = error;
        if (attempt < maxRetries) {
          // Exponential backoff: 10ms, 20ms, 40ms
          const delay = 10 * Math.pow(2, attempt - 1);
          await new Promise((resolve) => setTimeout(resolve, delay));
        }
      }
    }

    // Log error but don't throw - local jobs are already marked stale
    // Other instances will eventually get new jobs from templates
    logger.error(
      `Redis markAllStale publish failed after ${maxRetries} retries: ${String(lastError)}`
    );
  }

  /**
   * Handle stale notification from Pub/Sub
   */
  handleStaleNotification(jobId: string | null): void {
    if (jobId === null) {
      // Mark all local jobs stale
      for (const job of localCache.values()) {
        job.isStale = true;
      }
      logger.debug('Marked all local jobs as stale (Pub/Sub notification)');
    } else {
      for (const [key, job] of localCache) {
        if (key === jobKey(jobId) || key === jobKey(jobId, job.instanceId)) {
          job.isStale = true;
        }
      }
    }
  }

  /**
   * Get cache statistics
   */
  getStats(): { localCacheSize: number; isSubscribed: boolean } {
    // Update metrics
    poolMetrics.redisJobCacheSize.set(localCache.size);

    return {
      localCacheSize: localCache.size,
      isSubscribed: this.isSubscribed,
    };
  }

  /**
   * Cleanup subscriber on shutdown
   */
  async shutdown(): Promise<void> {
    if (this.subscriber) {
      try {
        await this.subscriber.unsubscribe(STALE_CHANNEL);
        await this.subscriber.quit();
      } catch (error) {
        logger.warn(`Error during Pub/Sub shutdown: ${String(error)}`);
      }
      this.subscriber = null;
      this.isSubscribed = false;
      logger.info('Redis job cache Pub/Sub subscriber shut down');
    }
  }
}

// =============================================================================
// SINGLETON
// =============================================================================

export const redisJobCache = new RedisJobCache();

// =============================================================================
// HELPER FUNCTIONS
// =============================================================================

/**
 * Create job info with current instance ID
 */
export function createJobInfo(prePoWHash: string, bits: number, timestamp: bigint): JobInfo {
  return {
    prePoWHash,
    bits,
    timestamp,
    isStale: false,
    instanceId: getInstanceId(),
  };
}
