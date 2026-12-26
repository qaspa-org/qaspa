/**
 * Stratum Server
 *
 * TCP server for mining connections using Stratum protocol.
 */

import { createServer, type Server, type Socket } from 'net';
import { EventEmitter } from 'events';
import type { Config } from '../config/schema';
import logger from '../utils/logger';
import { StratumConnection, type ConnectionCallbacks } from './connection';
import { ConnectionProtection, type ProtectionStats } from './protection';
import type { StratumJob } from './jobs';
import { poolMetrics } from '../monitoring/metrics';
import type { NetworkAdapter } from '../network/types';
import { generateConnectionId } from '../instance-identity';
import type { ShareRecordPhase } from './redis-rate-limiter';

export interface StratumStats {
  totalConnections: number;
  authorizedMiners: number;
  estimatedHashrate: number;
}

export class StratumServer extends EventEmitter {
  private server: Server | null = null;
  private readonly connections = new Map<string, StratumConnection>();
  private readonly protection: ConnectionProtection;
  private readonly config: Config;
  private readonly networkAdapter?: NetworkAdapter;

  constructor(config: Config, networkAdapter?: NetworkAdapter) {
    super();
    this.config = config;
    this.networkAdapter = networkAdapter;
    this.protection = new ConnectionProtection({
      maxSharesPerSecond: config.stratum.maxSharesPerSecond,
      maxInvalidSharesPercent: config.stratum.maxInvalidSharesPercent,
      banDurationMs: config.stratum.banDurationMs,
      multiInstanceEnabled: config.multiInstance.enabled,
      rateLimitWindowSeconds: config.multiInstance.rateLimitWindowSeconds,
    });
  }

  async start(): Promise<void> {
    this.protection.start();

    return new Promise((resolve, reject) => {
      this.server = createServer((socket) => {
        this.handleConnection(socket);
      });

      this.server.on('error', (error: Error) => {
        logger.error(`Stratum server error: ${error.message}`);
        reject(error);
      });

      this.server.listen(this.config.stratum.port, () => {
        logger.info(`Stratum server started on port ${String(this.config.stratum.port)}`);
        resolve();
      });
    });
  }

  async stop(): Promise<void> {
    this.protection.stop();

    // Close all connections
    for (const connection of this.connections.values()) {
      connection.close();
    }
    this.connections.clear();

    return new Promise((resolve) => {
      if (this.server) {
        this.server.close(() => {
          logger.info('Stratum server stopped');
          resolve();
        });
      } else {
        resolve();
      }
    });
  }

  private handleConnection(socket: Socket): void {
    // Wrap in async IIFE for proper async ban checking
    void this.handleConnectionAsync(socket);
  }

  private async handleConnectionAsync(socket: Socket): Promise<void> {
    const connectionId = generateConnectionId();
    const remoteAddress = socket.remoteAddress ?? 'unknown';

    logger.debug(`New miner connection: ${connectionId} from ${remoteAddress}`);

    // Check if banned (sync local cache first)
    if (this.protection.isBanned(remoteAddress)) {
      logger.warn(`Rejected connection from banned IP: ${remoteAddress}`);
      socket.destroy();
      return;
    }

    // For multi-instance: blocking Redis ban check (fail-closed on error)
    if (this.config.multiInstance.enabled) {
      // The connection adds its own listeners later. Until then a reset would be an uncaught error.
      const onEarlyError = (error: Error): void => {
        logger.debug(`Socket error before admission (${connectionId}): ${error.message}`);
      };
      socket.on('error', onEarlyError);
      try {
        const banned = await this.protection.isBannedAsync(remoteAddress);
        if (banned) {
          logger.warn(`Rejected connection from cross-instance banned IP: ${remoteAddress}`);
          socket.destroy();
          return;
        }
      } catch (error) {
        // Fail-closed: reject connection if Redis unavailable (security-first)
        logger.warn(`Redis ban check failed, rejecting connection (fail-closed): ${String(error)}`);
        socket.destroy();
        return;
      }
      // A socket that closed meanwhile emits no further 'close', so its slot would never be released.
      if (socket.destroyed) return;
      socket.off('error', onEarlyError);
    }

    // Check max connections
    if (this.connections.size >= this.config.stratum.maxConnections) {
      logger.warn(`Max connections reached, rejecting: ${connectionId}`);
      socket.destroy();
      return;
    }

    const callbacks: ConnectionCallbacks = {
      onSubscribe: (conn) => {
        this.emit('subscribe', conn);
      },
      onAuthorize: (conn, worker, address) => {
        this.emit('authorize', conn, worker, address);
        this.updateMetrics();
      },
      onSubmit: (conn, params) => {
        this.emit('submit', conn, params);
      },
      onDisconnect: (conn) => {
        this.connections.delete(conn.id);
        this.protection.removeConnection(conn.id);
        this.emit('disconnect', conn);
        this.updateMetrics();
        logger.debug(`Miner disconnected: ${conn.id}`);
      },
    };

    const connection = new StratumConnection(
      connectionId,
      socket,
      this.config,
      callbacks,
      this.networkAdapter
    );

    this.connections.set(connectionId, connection);
    this.updateMetrics();
  }

  /**
   * Broadcast new job to all authorized miners
   */
  broadcastJob(job: StratumJob): void {
    let sent = 0;
    for (const connection of this.connections.values()) {
      if (connection.isAuthorized) {
        connection.sendJob(job);
        sent++;
      }
    }
    logger.debug(`Job ${job.jobId} broadcast to ${String(sent)} miners`);
  }

  /**
   * Record share for rate limiting (sync - single instance)
   */
  recordShare(connectionId: string, ip: string, isValid: boolean, phase: ShareRecordPhase = 'all'): string | null {
    return this.protection.recordShare(connectionId, ip, isValid, phase);
  }

  /**
   * Record share for rate limiting (async - multi-instance with Redis)
   */
  async recordShareAsync(connectionId: string, ip: string, isValid: boolean, phase: ShareRecordPhase = 'all'): Promise<string | null> {
    return this.protection.recordShareMultiInstance(connectionId, ip, isValid, phase);
  }

  /**
   * Check if multi-instance mode is enabled
   */
  isMultiInstanceEnabled(): boolean {
    return this.config.multiInstance.enabled;
  }

  /**
   * Get a connection by ID
   */
  getConnection(connectionId: string): StratumConnection | undefined {
    return this.connections.get(connectionId);
  }

  /**
   * Get all connections
   */
  getConnections(): StratumConnection[] {
    return Array.from(this.connections.values());
  }

  /**
   * Get connection stats
   */
  getStats(): StratumStats {
    let authorized = 0;
    let totalHashrate = 0;

    for (const connection of this.connections.values()) {
      if (connection.isAuthorized) {
        authorized++;
        totalHashrate += connection.estimatedHashrate;
      }
    }

    return {
      totalConnections: this.connections.size,
      authorizedMiners: authorized,
      estimatedHashrate: totalHashrate,
    };
  }

  /**
   * Get set of currently connected payout addresses
   */
  getConnectedAddresses(): Set<string> {
    const addresses = new Set<string>();
    for (const connection of this.connections.values()) {
      if (connection.isAuthorized && connection.payoutAddress) {
        addresses.add(connection.payoutAddress);
      }
    }
    return addresses;
  }

  /**
   * Get protection stats
   */
  getProtectionStats(): ProtectionStats {
    return this.protection.getStats();
  }

  /**
   * Manually ban an IP
   */
  banIP(ip: string, reason: string): void {
    this.protection.ban(ip, reason);

    // Disconnect all connections from this IP
    for (const connection of this.connections.values()) {
      if (connection.remoteAddress === ip) {
        connection.close();
      }
    }
  }

  /**
   * Unban an IP
   */
  unbanIP(ip: string): boolean {
    return this.protection.unban(ip);
  }

  private updateMetrics(): void {
    const stats = this.getStats();
    poolMetrics.connectedMiners.set(stats.authorizedMiners);
    poolMetrics.poolHashrate.set(stats.estimatedHashrate);
  }
}
