/**
 * Qaspa Mining Pool - Entry Point
 *
 * Initializes all components and starts the pool.
 */

import express from 'express';
import logger from './utils/logger';
import { getErrorMessage } from './utils/errors';
import { loadConfig } from './config';
import { disconnectPrisma, checkDatabaseConnection } from './core/infrastructure';
import { initRedis, closeRedis } from './redis';
import { initInstanceId, getInstanceId } from './instance-identity';
import { redisJobCache } from './stratum/redis-job-cache';
import { QaspaNetworkAdapter } from './network/qaspa-adapter';
import { TemplateManager, BlockSubmitter } from './pool';
import type { Block } from './network/types';
import { HealthMonitor, getMetricsHandler, startMetricsUpdater, poolMetrics } from './monitoring';
import { createApiRouter } from './api';
import { StratumServer, JobManager, type StratumConnection, type StratumSubmitParams } from './stratum';
import { shutdownManager } from './utils/shutdown';
import { upsertStealthMiner, upsertRegularMiner, initStealthRepository } from './stealth';
import { createPayoutProcessor, type PayoutProcessor } from './treasury';

// Wallet Module
import {
  createWalletAdapter,
  WalletService,
  createWalletService,
  type WalletConfig,
} from './wallet';

// DDD Features
import { DomainEventEmitter } from './core';
import {
  BlockConfirmationService,
  BlockConfirmationJob,
  OnBlockOrphanedHandler,
  OnBlockRejectedHandler,
  PrismaBlockRepository,
} from './features/blocks';
import {
  PayoutRetryService,
  PayoutRetryJob,
  PrismaStealthPayoutRepository,
  OnPayoutRetriedHandler,
  OnPayoutConfirmedHandler,
} from './features/payouts';
import {
  HashrateAggregationJob,
  WorkerStatsRecordingJob,
  PoolStatsRecordingJob,
} from './features/miners';

// Rewards Feature
import {
  createRewardService,
  OnBlockConfirmedRewardHandler,
  PrismaShareRepository,
  PrismaRewardRepository,
  createStrategyFactory,
} from './features/rewards';

/**
 * Handle block submission with proper logging and metrics
 */
async function handleBlockSubmission(
  blockSubmitter: BlockSubmitter,
  block: Block,
  workerName: string
): Promise<void> {
  try {
    const result = await blockSubmitter.submitBlock(block, workerName);
    if (result.success) {
      poolMetrics.blocksFound.inc();
      logger.info(`Block submitted successfully by ${workerName}`);
    } else {
      poolMetrics.blockRejections.inc();
      logger.warn(`Block rejected (worker: ${workerName}): ${result.error ?? 'unknown'}`);
    }
  } catch (error) {
    const errMsg = getErrorMessage(error);
    logger.error(`Failed to submit block (worker: ${workerName}): ${errMsg}`);
    poolMetrics.blockRejections.inc();
  }
}

async function main(): Promise<void> {
  logger.info('Starting qaspa-pool...');

  const config = loadConfig();
  logger.info(`Configuration loaded (network: ${config.network.id})`);

  // Initialize instance identity for multi-instance support
  const instanceId = initInstanceId(config.multiInstance.instanceId);
  logger.info(`Instance ID: ${instanceId} (multi-instance: ${config.multiInstance.enabled ? 'enabled' : 'disabled'})`);

  // Initialize stealth repository with network config
  initStealthRepository(config.network.id);

  // Initialize infrastructure
  const dbConnected = await checkDatabaseConnection();
  if (!dbConnected) {
    throw new Error('Failed to connect to database');
  }
  logger.info('Database connected (Prisma)');
  await initRedis(config);

  // Initialize network adapter
  const network = new QaspaNetworkAdapter({
    networkId: config.network.id,
    rpcUrl: config.network.wrpcUrl ?? `wss://${config.network.id}.qaspa.network:17110`,
  });

  // Set pool configuration for block templates
  network.setPoolConfig(config.pool.address, config.pool.extraData);

  await network.connect();

  // Verify node is ready
  const isReady = await network.isReady();
  if (!isReady) {
    logger.warn('Node is not synced, pool may receive stale templates');
  }

  // Initialize pool components
  const templateManager = new TemplateManager(network, config);
  const blockSubmitter = new BlockSubmitter(network);

  // ==========================================================================
  // DDD FEATURES: Block Confirmation & Payout Retry
  // ==========================================================================

  // Domain Event Emitter
  const eventEmitter = new DomainEventEmitter();

  // Prisma Repositories
  const blockRepository = new PrismaBlockRepository();
  const payoutRepository = new PrismaStealthPayoutRepository();
  const shareRepository = new PrismaShareRepository();
  const rewardRepository = new PrismaRewardRepository();

  // ==========================================================================
  // WALLET SERVICE (optional)
  // ==========================================================================

  let walletService: WalletService | undefined;

  if (config.wallet.privateKey || config.wallet.privateKeyFile) {
    try {
      const walletConfig: WalletConfig = {
        privateKey: config.wallet.privateKey,
        privateKeyFile: config.wallet.privateKeyFile,
        minPoolBalance: BigInt(config.wallet.minPoolBalance),
        maxOutputsPerTx: config.wallet.maxOutputsPerTx,
        maxRetries: config.wallet.maxRetries,
        retryDelayMs: config.wallet.retryDelayMs,
      };

      // Get RpcClient from network adapter (kaspa-wasm type)
      // Check if network is connected before accessing RpcClient
      if (!network.connected) {
        throw new Error('Network not connected - cannot initialize wallet');
      }

      // getRpcClient() throws if not initialized, so no null check needed
      const rpcClient = network.getRpcClient();

      const wallet = await createWalletAdapter(
        rpcClient,
        config.network.id,
        walletConfig
      );

      walletService = createWalletService(wallet, walletConfig);
      logger.info(`Wallet initialized (address: ${walletService.getAddress()})`);
    } catch (error) {
      const errMsg = getErrorMessage(error);
      logger.error(`Failed to initialize wallet: ${errMsg}`);
      logger.warn('Wallet payouts will be disabled');
    }
  } else {
    logger.info('Wallet not configured - payouts disabled');
  }

  // ==========================================================================
  // REWARD SERVICE
  // ==========================================================================

  const strategyFactory = createStrategyFactory(config.rewards, shareRepository);
  const rewardService = createRewardService(
    strategyFactory,
    shareRepository,
    rewardRepository,
    eventEmitter,
    {
      strategy: config.rewards.strategy,
      poolFeePercent: config.rewards.poolFeePercent,
      pplnsWindowSize: config.rewards.pplnsWindowSize,
      minSharesForPplns: config.rewards.minSharesForPplns,
    }
  );

  logger.info(`Reward service initialized (strategy: ${rewardService.getCurrentStrategy()})`);

  // Domain Services
  const blockConfirmationService = new BlockConfirmationService(
    blockRepository,
    network,
    eventEmitter,
    { confirmationsRequired: 100, batchSize: 50 }
  );

  const payoutRetryService = new PayoutRetryService(
    payoutRepository,
    eventEmitter,
    { maxRetries: 5, baseDelayMs: 60_000, maxDelayMs: 3_600_000, batchSize: 50 }
  );

  // Event Handlers
  // Reward distribution handler (PPLNS/PPS/Solo)
  const onBlockConfirmedRewardHandler = new OnBlockConfirmedRewardHandler(rewardService);
  eventEmitter.on('block.confirmed', onBlockConfirmedRewardHandler);

  const onBlockOrphanedHandler = new OnBlockOrphanedHandler();
  eventEmitter.on('block.orphaned', onBlockOrphanedHandler);

  const onBlockRejectedHandler = new OnBlockRejectedHandler();
  eventEmitter.on('block.rejected', onBlockRejectedHandler);

  const onPayoutRetriedHandler = new OnPayoutRetriedHandler();
  eventEmitter.on('payout.retried', onPayoutRetriedHandler);

  const onPayoutConfirmedHandler = new OnPayoutConfirmedHandler();
  eventEmitter.on('payout.confirmed', onPayoutConfirmedHandler);

  // Scheduled Jobs
  const blockConfirmationJob = new BlockConfirmationJob(
    blockConfirmationService,
    { intervalMs: 30_000 } // 30 seconds
  );

  const payoutRetryJob = new PayoutRetryJob(
    payoutRetryService,
    { intervalMs: 300_000 } // 5 minutes
  );

  const hashrateAggregationJob = new HashrateAggregationJob({
    intervalMs: 300_000, // 5 minutes
    periodMinutes: 5,
    retentionDays: 30,
  });

  // Start DDD jobs
  blockConfirmationJob.start();
  payoutRetryJob.start();
  hashrateAggregationJob.start();
  logger.info('Block confirmation, payout retry, and hashrate aggregation jobs started');

  // Initialize Redis job cache Pub/Sub for multi-instance (will be connected after stratum init)
  let jobCacheCleanup: (() => Promise<void>) | null = null;

  // Start template manager
  try {
    await templateManager.start();
  } catch (error) {
    const message = getErrorMessage(error);
    logger.warn(`Failed to start template manager: ${message}`);
    logger.info('Template manager will retry when node provides templates');
  }

  // Initialize monitoring
  const healthMonitor = new HealthMonitor(network, templateManager);
  const stopMetricsUpdater = startMetricsUpdater(templateManager);

  // Start monitoring HTTP server
  const startTime = Date.now();
  const monitoringApp = express();

  // Lazy reference to stratum server (initialized later)
  let stratumServerRef: StratumServer | null = null;

  // Enable JSON parsing for API
  monitoringApp.use(express.json());

  // Enable CORS for dashboard (development only, use nginx proxy in production)
  monitoringApp.use((_req, res, next) => {
    if (config.nodeEnv === 'development') {
      res.setHeader('Access-Control-Allow-Origin', '*');
      res.setHeader('Access-Control-Allow-Methods', 'GET, POST, OPTIONS');
      res.setHeader('Access-Control-Allow-Headers', 'Content-Type');
    }
    next();
  });

  // Mount health endpoints
  monitoringApp.use(healthMonitor.createRouter());
  monitoringApp.get('/metrics', getMetricsHandler());

  // Mount REST API
  monitoringApp.use(createApiRouter({
    templateManager,
    startTime,
    getConnectedAddresses: () => stratumServerRef?.getConnectedAddresses() ?? new Set(),
  }));

  const monitoringServer = monitoringApp.listen(config.monitoring.port, () => {
    logger.info(`Monitoring server started on port ${String(config.monitoring.port)}`);
  });

  // Register cleanup handlers (called in reverse order)
  shutdownManager.register(async () => {
    await new Promise<void>((resolve) => {
      monitoringServer.close(() => {
        resolve();
      });
    });
    logger.info('Monitoring server stopped');
  });

  shutdownManager.register(() => {
    stopMetricsUpdater();
    return Promise.resolve();
  });

  shutdownManager.register(() => {
    templateManager.stop();
    return Promise.resolve();
  });

  // Stop DDD jobs
  shutdownManager.register(() => {
    blockConfirmationJob.stop();
    payoutRetryJob.stop();
    hashrateAggregationJob.stop();
    logger.info('DDD jobs stopped');
    return Promise.resolve();
  });

  shutdownManager.register(async () => {
    await network.disconnect();
  });

  // Redis job cache Pub/Sub cleanup
  if (jobCacheCleanup !== null) {
    const cleanupFn: () => Promise<void> = jobCacheCleanup;
    shutdownManager.register(async () => {
      await cleanupFn();
      logger.info('Redis job cache Pub/Sub cleaned up');
    });
  }

  shutdownManager.register(async () => {
    await closeRedis();
  });

  shutdownManager.register(async () => {
    await disconnectPrisma();
    logger.info('Database disconnected (Prisma)');
  });

  // Log current state
  const template = templateManager.getCurrentTemplate();
  if (template) {
    logger.info(
      `Initial template received (daaScore: ${template.block.header.daaScore.toString()}, txCount: ${String(template.block.transactions.length)})`
    );
  }

  // Initialize Stratum server
  const jobManager = new JobManager();
  const stratumServer = new StratumServer(config);
  stratumServerRef = stratumServer;

  // ==========================================================================
  // STATS RECORDING JOBS
  // ==========================================================================

  // Worker stats recording (every 1 minute) - source data for hashrate aggregation
  const workerStatsRecordingJob = new WorkerStatsRecordingJob(stratumServer, {
    intervalMs: 60_000, // 1 minute
    offlineThresholdMs: 300_000, // 5 minutes
  });

  // Pool stats recording (every 5 minutes) - pool-wide statistics for dashboard
  const poolStatsRecordingJob = new PoolStatsRecordingJob(stratumServer, {
    intervalMs: 300_000, // 5 minutes
    networkId: config.network.id,
  });

  // Start stats recording jobs
  workerStatsRecordingJob.start();
  poolStatsRecordingJob.start();
  logger.info('Worker and pool stats recording jobs started');

  // Enable multi-instance mode for job manager (Redis job cache)
  if (config.multiInstance.enabled) {
    jobManager.enableMultiInstance();
    logger.info('Multi-instance mode enabled for JobManager');
  }

  // Initialize Redis job cache Pub/Sub for multi-instance stale notifications
  if (config.multiInstance.enabled && config.multiInstance.pubSubEnabled) {
    try {
      await redisJobCache.initSubscriber((jobId: string | null) => {
        jobManager.getShareValidator().handleStaleNotification(jobId);
      });
      jobCacheCleanup = async () => {
        await redisJobCache.shutdown();
      };
      logger.info('Redis job cache Pub/Sub initialized for multi-instance mode');
    } catch (error) {
      logger.warn(`Failed to init Redis job cache Pub/Sub: ${getErrorMessage(error)}`);
    }
  }

  // Initialize payout processor
  let payoutProcessor: PayoutProcessor | null = null;
  if (config.pool.stealthPayoutsEnabled) {
    payoutProcessor = createPayoutProcessor(
      network,
      config,
      {
        minPayoutAmount: BigInt(config.pool.minPayout),
        payoutIntervalMs: config.pool.payoutIntervalMs,
        maxOutputsPerTx: config.pool.maxPayoutsPerTx,
      },
      walletService // Pass wallet service for actual transactions
    );
    payoutProcessor.start();

    if (walletService) {
      logger.info('Payout processor started with wallet integration');
    } else {
      logger.warn('Payout processor started WITHOUT wallet - transactions will fail');
    }
  }

  // Create job when template updates
  templateManager.subscribe((newTemplate) => {
    const job = jobManager.createJob(newTemplate, true);
    stratumServer.broadcastJob(job);
    logger.debug(`New job broadcast: ${job.jobId}`);
  });

  // Create initial job from current template (if available)
  const initialTemplate = templateManager.getCurrentTemplate();
  if (initialTemplate) {
    const initialJob = jobManager.createJob(initialTemplate, false);
    logger.info(`Initial job created: ${initialJob.jobId}`);
  }

  // Handle miner authorization - persist to database and send current job
  stratumServer.on('authorize', (connection: StratumConnection, workerName: string, address: string) => {
    // Send current job to newly authorized miner
    const currentJob = jobManager.getCurrentJob();
    if (currentJob) {
      connection.sendJob(currentJob);
      logger.debug(`Sent current job ${currentJob.jobId} to newly authorized miner ${connection.id}`);
    }

    if (connection.stealthAddress) {
      // Stealth miner - save with stealth keys
      upsertStealthMiner(address, workerName, connection.stealthAddress)
        .catch((error: unknown) => {
          const errMsg = getErrorMessage(error);
          logger.error(`Failed to save stealth miner: ${errMsg}`);
        });
    } else if (address) {
      // Regular miner - save with payout address
      upsertRegularMiner(address, workerName, address)
        .catch((error: unknown) => {
          const errMsg = getErrorMessage(error);
          logger.error(`Failed to save regular miner: ${errMsg}`);
        });
    }
  });

  // Handle share submissions
  // Use async handler for multi-instance (Redis job lookup + rate limiting), sync for single-instance
  const isMultiInstance = config.multiInstance.enabled;

  stratumServer.on('submit', (connection: StratumConnection, params: StratumSubmitParams) => {
    const submission = {
      jobId: params.jobId,
      nonce: params.nonce,
      extranonce2: params.extranonce2,
      timestamp: params.timestamp,
      extranonce1: connection.extranonce1,
    };

    // Async handler for multi-instance (Redis job lookup + rate limiting)
    const handleShareAsync = async (result: { valid: boolean; isBlock: boolean; error?: string }) => {
      // Record share for rate limiting (async with Redis)
      const rateLimitError = await stratumServer.recordShareAsync(
        connection.id,
        connection.remoteAddress,
        result.valid
      );

      if (rateLimitError) {
        connection.rejectShare(params.messageId, rateLimitError);
        connection.close();
        return;
      }

      finalizeShare(result);
    };

    // Sync handler for single-instance
    const handleShareSync = (result: { valid: boolean; isBlock: boolean; error?: string }) => {
      // Record share for rate limiting (sync, local only)
      const rateLimitError = stratumServer.recordShare(
        connection.id,
        connection.remoteAddress,
        result.valid
      );

      if (rateLimitError) {
        connection.rejectShare(params.messageId, rateLimitError);
        connection.close();
        return;
      }

      finalizeShare(result);
    };

    // Common finalization logic
    const finalizeShare = (result: { valid: boolean; isBlock: boolean; error?: string }) => {
      // Record share for pool stats (cumulative counters)
      poolStatsRecordingJob.recordShare(result.valid);

      if (result.valid) {
        connection.acceptShare(params.messageId);
        poolMetrics.sharesTotal.inc({ status: 'accepted' });

        if (result.isBlock) {
          // Submit block to network
          const currentTemplate = templateManager.getCurrentTemplate();
          if (currentTemplate && connection.workerName) {
            // Fire async submission with proper error handling
            void handleBlockSubmission(blockSubmitter, currentTemplate.block, connection.workerName);
          }
        }
      } else {
        connection.rejectShare(params.messageId, result.error ?? 'Invalid share');
        poolMetrics.sharesTotal.inc({ status: 'rejected' });
      }
    };

    if (isMultiInstance) {
      // Async validation with Redis job lookup + rate limiting for cross-instance support
      jobManager.getShareValidator().validateShareAsync(submission, connection.difficulty)
        .then((result) => handleShareAsync(result))
        .catch((error: unknown) => {
          const errMsg = getErrorMessage(error);
          logger.error(`Share validation error: ${errMsg}`);
          connection.rejectShare(params.messageId, 'Internal error');
          poolMetrics.sharesTotal.inc({ status: 'rejected' });
        });
    } else {
      // Sync validation for single-instance (faster, no Redis overhead)
      const result = jobManager.getShareValidator().validateShare(submission, connection.difficulty);
      handleShareSync(result);
    }
  });

  // Start Stratum server
  await stratumServer.start();

  // Register Stratum cleanup
  shutdownManager.register(async () => {
    await stratumServer.stop();
  });

  // Register stats recording jobs cleanup
  shutdownManager.register(() => {
    workerStatsRecordingJob.stop();
    poolStatsRecordingJob.stop();
    logger.info('Stats recording jobs stopped');
    return Promise.resolve();
  });

  // Register payout processor cleanup
  if (payoutProcessor) {
    const processor = payoutProcessor;
    shutdownManager.register(() => {
      processor.stop();
      return Promise.resolve();
    });
  }

  logger.info('qaspa-pool started successfully');
  logger.info(`  Network: ${config.network.id}`);
  logger.info(`  Pool address: ${config.pool.address}`);
  logger.info(`  Stratum: tcp://0.0.0.0:${String(config.stratum.port)}`);
  logger.info(`  Monitoring: http://localhost:${String(config.monitoring.port)}/health`);
  logger.info(`  Metrics: http://localhost:${String(config.monitoring.port)}/metrics`);
  logger.info(`  API: http://localhost:${String(config.monitoring.port)}/api/v1/stats`);

  // Export for potential testing
  (globalThis as Record<string, unknown>).__qaspaPool = {
    network,
    templateManager,
    blockSubmitter,
    healthMonitor,
    stratumServer,
    jobManager,
    payoutProcessor,
    config,
  };

  // Keep the process running
  await new Promise(() => {
    // This promise never resolves, keeping the process alive
    // Shutdown will be triggered by signal handlers
  });
}

main().catch((error: unknown) => {
  const message = getErrorMessage(error);
  logger.error(`Failed to start qaspa-pool: ${message}`);
  process.exit(1);
});
