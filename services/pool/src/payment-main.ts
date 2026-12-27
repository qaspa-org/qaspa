/**
 * Qaspa Mining Pool - Payment Service Entry Point
 *
 * Isolated service for processing miner payouts.
 * Does NOT run: Stratum server, API server, template manager, stats recording
 */

import logger from './utils/logger';
import { getErrorMessage } from './utils/errors';
import { loadConfig } from './config';
import { disconnectPrisma, checkDatabaseConnection } from './core/infrastructure';
import { initRedis, closeRedis } from './redis';
import { initInstanceId } from './instance-identity';
import { QaspaNetworkAdapter } from './network/qaspa-adapter';
import { shutdownManager } from './utils/shutdown';
import { initStealthRepository } from './stealth';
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
import { OnPayoutConfirmedHandler } from './features/payouts';

// Rewards Feature (for block confirmed handler)
import {
  createRewardService,
  OnBlockConfirmedRewardHandler,
  PrismaShareRepository,
  PrismaRewardRepository,
  createStrategyFactory,
} from './features/rewards';

async function main(): Promise<void> {
  logger.info('Starting qaspa-pool Payment Service...');

  const config = loadConfig();
  logger.info(`Configuration loaded (network: ${config.network.id})`);

  // Initialize instance identity
  const instanceId = initInstanceId(config.multiInstance.instanceId ?? 'payment');
  logger.info(`Instance ID: ${instanceId}`);

  // Initialize stealth repository with network config
  initStealthRepository(config.network.id);

  // Initialize infrastructure
  const dbConnected = await checkDatabaseConnection();
  if (!dbConnected) {
    throw new Error('Failed to connect to database');
  }
  logger.info('Database connected (Prisma)');
  await initRedis(config);

  // Initialize network adapter (needed for wallet RPC)
  const network = new QaspaNetworkAdapter({
    networkId: config.network.id,
    rpcUrl: config.network.wrpcUrl ?? `wss://${config.network.id}.qaspa.network:17110`,
  });

  await network.connect();

  // Verify node is ready
  const isReady = await network.isReady();
  if (!isReady) {
    logger.warn('Node is not synced, payouts may be delayed');
  }

  // ==========================================================================
  // WALLET SERVICE (REQUIRED for payment service)
  // ==========================================================================

  if (!config.wallet.privateKey && !config.wallet.privateKeyFile) {
    throw new Error('Wallet not configured - payment service requires wallet');
  }

  let walletService: WalletService;

  try {
    const walletConfig: WalletConfig = {
      privateKey: config.wallet.privateKey,
      privateKeyFile: config.wallet.privateKeyFile,
      minPoolBalance: BigInt(config.wallet.minPoolBalance),
      maxOutputsPerTx: config.wallet.maxOutputsPerTx,
      maxRetries: config.wallet.maxRetries,
      retryDelayMs: config.wallet.retryDelayMs,
    };

    // Get RpcClient from network adapter
    if (!network.connected) {
      throw new Error('Network not connected - cannot initialize wallet');
    }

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
    throw new Error(`Failed to initialize wallet: ${errMsg}`);
  }

  // ==========================================================================
  // DDD FEATURES: Block Confirmation
  // ==========================================================================

  // Domain Event Emitter
  const eventEmitter = new DomainEventEmitter();

  // Prisma Repositories
  const blockRepository = new PrismaBlockRepository();
  const shareRepository = new PrismaShareRepository();
  const rewardRepository = new PrismaRewardRepository();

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

  // Event Handlers
  // Reward distribution handler (PPLNS/PPS/Solo)
  const onBlockConfirmedRewardHandler = new OnBlockConfirmedRewardHandler(rewardService);
  eventEmitter.on('block.confirmed', onBlockConfirmedRewardHandler);

  const onBlockOrphanedHandler = new OnBlockOrphanedHandler();
  eventEmitter.on('block.orphaned', onBlockOrphanedHandler);

  const onBlockRejectedHandler = new OnBlockRejectedHandler();
  eventEmitter.on('block.rejected', onBlockRejectedHandler);

  const onPayoutConfirmedHandler = new OnPayoutConfirmedHandler();
  eventEmitter.on('payout.confirmed', onPayoutConfirmedHandler);

  // Scheduled Jobs
  const blockConfirmationJob = new BlockConfirmationJob(
    blockConfirmationService,
    { intervalMs: 30_000 } // 30 seconds
  );

  // There is no payout retry job. Old FAILED payouts stay reserved until an operator
  // reconciles them, and resetting them to PENDING would erase the recorded error.
  blockConfirmationJob.start();
  logger.info('Block confirmation job started');

  // ==========================================================================
  // PAYOUT PROCESSOR
  // ==========================================================================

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
      walletService
    );
    payoutProcessor.start();
    logger.info('Payout processor started');
  } else {
    logger.warn('Stealth payouts disabled in config');
  }

  // ==========================================================================
  // SHUTDOWN HANDLERS
  // ==========================================================================

  // Stop DDD jobs
  shutdownManager.register(() => {
    blockConfirmationJob.stop();
    logger.info('DDD jobs stopped');
    return Promise.resolve();
  });

  // Stop payout processor
  if (payoutProcessor) {
    const processor = payoutProcessor;
    shutdownManager.register(() => {
      processor.stop();
      logger.info('Payout processor stopped');
      return Promise.resolve();
    });
  }

  // Disconnect network
  shutdownManager.register(async () => {
    await network.disconnect();
  });

  // Close Redis
  shutdownManager.register(async () => {
    await closeRedis();
  });

  // Disconnect database
  shutdownManager.register(async () => {
    await disconnectPrisma();
    logger.info('Database disconnected (Prisma)');
  });

  // ==========================================================================
  // STARTUP COMPLETE
  // ==========================================================================

  logger.info('Payment Service started successfully');
  logger.info(`  Network: ${config.network.id}`);
  logger.info(`  Wallet: ${walletService.getAddress()}`);
  logger.info(`  Min payout: ${config.pool.minPayout.toString()} sompi`);
  logger.info(`  Payout interval: ${String(config.pool.payoutIntervalMs / 1000)}s`);

  // Keep the process running
  await new Promise(() => {
    // This promise never resolves, keeping the process alive
    // Shutdown will be triggered by signal handlers
  });
}

main().catch((error: unknown) => {
  const message = getErrorMessage(error);
  logger.error(`Failed to start Payment Service: ${message}`);
  process.exit(1);
});
