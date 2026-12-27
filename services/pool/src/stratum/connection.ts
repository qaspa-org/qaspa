/**
 * Stratum Connection Handler
 *
 * Handles individual miner connections and Stratum protocol messages.
 */

import { Socket } from 'net';
import { EventEmitter } from 'events';
import type { Config } from '../config/schema';
import { getErrorMessage } from '../utils/errors';
import logger from '../utils/logger';
import type { StratumJob } from './jobs';
import { VariableDifficulty } from './vardiff';
import {
  parseStealthAddress,
  isStealthAddress,
  type StealthAddress
} from '../stealth/address';
import type { NetworkAdapter } from '../network/types';
import { generateExtranonce1 } from '../instance-identity';

// Match the Stratum bridge's line limit. The terminating LF is excluded.
const MAX_STRATUM_LINE_BYTES = 64 * 1024;

/** Keep client text from adding log lines or changing terminal display. */
function escapeForLog(text: string): string {
  return text.replace(
    /[\\\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/gu,
    (char) => (char === '\\' ? '\\\\' : `\\u{${char.codePointAt(0)?.toString(16) ?? ''}}`)
  );
}

export interface ConnectionCallbacks {
  onSubscribe: (conn: StratumConnection) => void;
  onAuthorize: (conn: StratumConnection, worker: string, address: string) => void;
  onSubmit: (conn: StratumConnection, params: StratumSubmitParams) => void;
  onDisconnect: (conn: StratumConnection) => void;
}

export interface StratumSubmitParams {
  messageId: number | string | null;
  workerName: string;
  jobId: string;
  extranonce2: string;
  timestamp: string;
  nonce: string;
}

interface StratumMessage {
  id: number | string | null;
  method?: string;
  params?: unknown[];
  result?: unknown;
  error?: unknown;
}

export class StratumConnection extends EventEmitter {
  readonly id: string;
  readonly remoteAddress: string;

  private socket: Socket;
  private pendingLine: Buffer | null = null;
  private pendingBytes = 0;

  isSubscribed = false;
  isAuthorized = false;
  workerName: string | null = null;
  payoutAddress: string | null = null;
  stealthAddress: StealthAddress | null = null;
  extranonce1: string;

  private vardiff: VariableDifficulty;
  difficulty: number;

  sharesSubmitted = 0;
  sharesAccepted = 0;
  lastShareTime = 0;
  estimatedHashrate = 0;
  connectedAt: number;

  private callbacks: ConnectionCallbacks;
  private readonly networkAdapter?: NetworkAdapter;

  constructor(
    id: string,
    socket: Socket,
    config: Config,
    callbacks: ConnectionCallbacks,
    networkAdapter?: NetworkAdapter
  ) {
    super();
    this.id = id;
    this.socket = socket;
    this.remoteAddress = socket.remoteAddress ?? 'unknown';
    this.callbacks = callbacks;
    this.networkAdapter = networkAdapter;
    this.difficulty = config.stratum.initialDifficulty;
    this.connectedAt = Date.now();
    this.extranonce1 = generateExtranonce1();

    this.vardiff = new VariableDifficulty({
      initialDifficulty: config.stratum.initialDifficulty,
      targetSharesPerMinute: config.stratum.sharesPerMinute,
      minDifficulty: 64,
      maxDifficulty: 65536,
    });

    this.setupSocket();
  }

  private setupSocket(): void {
    this.socket.on('data', (data: Buffer) => {
      this.processData(data);
    });

    this.socket.on('close', () => {
      logger.debug(`Connection closed: ${this.id}`);
      this.callbacks.onDisconnect(this);
    });

    this.socket.on('error', (error: Error) => {
      logger.error(`Socket error (${this.id}): ${error.message}`);
    });

    this.socket.on('timeout', () => {
      logger.debug(`Socket timeout: ${this.id}`);
      this.socket.destroy();
    });

    this.socket.setTimeout(300000);
  }

  private processData(data: Buffer): void {
    let offset = 0;
    while (offset < data.length && !this.socket.destroyed) {
      const newline = data.indexOf(0x0a, offset);
      const end = newline === -1 ? data.length : newline;
      const lineBytes = this.pendingBytes + end - offset;

      if (lineBytes > MAX_STRATUM_LINE_BYTES) {
        this.pendingLine = null;
        this.pendingBytes = 0;
        this.socket.destroy();
        return;
      }

      if (newline === -1 || this.pendingLine) {
        // Grow geometrically to keep total copying linear across fragments.
        if (!this.pendingLine || this.pendingLine.length < lineBytes) {
          const capacity = Math.min(
            MAX_STRATUM_LINE_BYTES,
            Math.max(lineBytes, 2 * (this.pendingLine?.length ?? 0))
          );
          const next = Buffer.alloc(capacity);
          this.pendingLine?.copy(next, 0, 0, this.pendingBytes);
          this.pendingLine = next;
        }
        data.copy(this.pendingLine, this.pendingBytes, offset, end);
        this.pendingBytes = lineBytes;
        if (newline === -1) return;
      }

      const line = (this.pendingLine
        ? this.pendingLine.toString('utf8', 0, lineBytes)
        : data.toString('utf8', offset, end)
      ).trim();
      this.pendingLine = null;
      this.pendingBytes = 0;
      if (line) this.handleMessage(line);
      offset = end + 1;
    }
  }

  private handleMessage(line: string): void {
    try {
      const message = JSON.parse(line) as StratumMessage;

      if (message.method) {
        switch (message.method) {
          case 'mining.subscribe':
            this.handleSubscribe(message);
            break;
          case 'mining.authorize':
            this.handleAuthorize(message);
            break;
          case 'mining.submit':
            this.handleSubmit(message);
            break;
          case 'mining.extranonce.subscribe':
            this.sendResponse(message.id ?? 0, true);
            break;
          default:
            logger.warn(`Unknown Stratum method: ${escapeForLog(String(message.method))}`);
        }
      }
    } catch (error) {
      // JSON.parse errors quote part of the client's text.
      const errorMsg = escapeForLog(getErrorMessage(error));
      logger.error(`Failed to parse Stratum message: ${errorMsg}`);
    }
  }

  private handleSubscribe(message: StratumMessage): void {
    this.isSubscribed = true;

    const subscriptionId = this.id + '_' + Date.now().toString(36);
    const extranonce2Size = 8;

    this.sendResponse(message.id ?? 0, [
      [['mining.notify', subscriptionId]],
      this.extranonce1,
      extranonce2Size,
    ]);

    this.sendDifficultyUpdate(this.difficulty);

    logger.debug(`Miner subscribed: ${this.id}`);
    this.callbacks.onSubscribe(this);
  }

  private handleAuthorize(message: StratumMessage): void {
    if (!Array.isArray(message.params) || message.params.length < 2) {
      this.sendError(message.id ?? 0, 24, 'Invalid params');
      return;
    }

    const workerString = String(message.params[0]);
    const password = String(message.params[1]);

    // Password length validation (DoS protection)
    if (password.length > 128) {
      logger.warn(`Password too long from ${this.remoteAddress} (${String(password.length)} chars)`);
      this.sendError(message.id ?? 0, 24, 'Password too long');
      return;
    }

    const { workerName, address, stealthAddress } = this.parseWorkerString(workerString);

    // Validate regular (non-stealth) addresses using NetworkAdapter
    if (address && !stealthAddress && this.networkAdapter) {
      if (!this.networkAdapter.validateAddress(address)) {
        logger.warn(`Invalid payout address from ${this.remoteAddress}: ${address.substring(0, 30)}...`);
        this.sendError(message.id ?? 0, 24, 'Invalid payout address');
        return;
      }
    }

    const customDifficulty = this.parseDifficultyFromPassword(password);
    if (customDifficulty !== null) {
      this.difficulty = customDifficulty;
      this.vardiff.setDifficulty(customDifficulty);
      this.sendDifficultyUpdate(customDifficulty);
    }

    this.workerName = workerName;
    this.payoutAddress = address;
    this.stealthAddress = stealthAddress;
    this.isAuthorized = true;

    this.sendResponse(message.id ?? 0, true);

    // Always send difficulty after authorize response
    // Miners skip notifications during auth wait, so they need difficulty re-sent
    this.sendDifficultyUpdate(this.difficulty);

    const stealthFlag = stealthAddress ? 'true' : 'false';
    logger.info(
      `Miner authorized: ${this.id} (worker: ${workerName}, stealth: ${stealthFlag}, diff: ${String(this.difficulty)})`
    );

    this.callbacks.onAuthorize(this, workerName, address);
  }

  private handleSubmit(message: StratumMessage): void {
    if (!this.isAuthorized) {
      this.sendError(message.id ?? 0, 24, 'Unauthorized');
      return;
    }

    const params = message.params;
    if (!Array.isArray(params) || params.length < 5) {
      this.sendError(message.id ?? 0, 20, 'Invalid params');
      return;
    }

    this.sharesSubmitted++;
    this.lastShareTime = Date.now();

    const newDifficulty = this.vardiff.recordShare();
    if (newDifficulty !== this.difficulty) {
      this.difficulty = newDifficulty;
      this.sendDifficultyUpdate(newDifficulty);
    }

    const submitParams: StratumSubmitParams = {
      messageId: message.id,
      workerName: String(params[0]),
      jobId: String(params[1]),
      extranonce2: String(params[2]),
      timestamp: String(params[3]),
      nonce: String(params[4]),
    };

    this.callbacks.onSubmit(this, submitParams);
  }

  private parseWorkerString(workerString: string): {
    workerName: string;
    address: string;
    stealthAddress: StealthAddress | null;
  } {
    // Limit length to prevent DoS attacks
    if (workerString.length > 256) {
      logger.warn(`Worker string too long (${String(workerString.length)} chars), truncating`);
      workerString = workerString.substring(0, 256);
    }

    // Sanitize: only allow alphanumeric, dots, colons, and dashes (valid for addresses)
    const sanitized = workerString.replace(/[^a-zA-Z0-9._:-]/g, '');
    if (sanitized !== workerString) {
      logger.warn(`Worker string contained invalid characters, sanitized`);
      workerString = sanitized;
    }

    const parts = workerString.split('.');

    if (parts.length === 1) {
      return { workerName: parts[0], address: '', stealthAddress: null };
    }

    const workerName = parts[0];
    const addressPart = parts.slice(1).join('.');

    if (isStealthAddress(addressPart)) {
      return {
        workerName,
        address: addressPart,
        stealthAddress: this.tryParseStealthAddress(addressPart),
      };
    }

    return { workerName, address: addressPart, stealthAddress: null };
  }

  private tryParseStealthAddress(address: string): StealthAddress | null {
    try {
      return parseStealthAddress(address);
    } catch {
      return null;
    }
  }

  private parseDifficultyFromPassword(password: string): number | null {
    const match = /d=(\d+)/.exec(password);
    if (match) {
      const diff = parseInt(match[1], 10);
      if (diff >= 64 && diff <= 65536) {
        return diff;
      }
    }
    return null;
  }

  sendJob(job: StratumJob): void {
    const params = [
      job.jobId,
      job.prePoWHash,
      job.timestamp.toString(),
      job.target,
      job.cleanJobs,
    ];
    logger.debug(`Sending job: ${JSON.stringify(params)}`);
    this.sendNotification('mining.notify', params);
  }

  sendDifficultyUpdate(difficulty: number): void {
    this.sendNotification('mining.set_difficulty', [difficulty]);
  }

  acceptShare(messageId: number | string | null): void {
    this.sharesAccepted++;
    this.estimatedHashrate = this.vardiff.getEstimatedHashrate();

    if (messageId !== null) {
      this.sendResponse(messageId, true);
    }
  }

  rejectShare(messageId: number | string | null, reason: string): void {
    if (messageId !== null) {
      this.sendError(messageId, 21, reason);
    }
  }

  close(): void {
    // Keep the close listener so the server releases this connection's slot.
    this.socket.destroy();
  }

  getUptime(): number {
    return Date.now() - this.connectedAt;
  }

  private sendResponse(id: number | string, result: unknown): void {
    this.send({ id, result, error: null });
  }

  private sendError(id: number | string, code: number, message: string): void {
    this.send({ id, result: null, error: [code, message, null] });
  }

  private sendNotification(method: string, params: unknown[]): void {
    this.send({ id: null, method, params });
  }

  private send(message: object): void {
    if (!this.socket.destroyed) {
      this.socket.write(JSON.stringify(message) + '\n');
    }
  }
}
