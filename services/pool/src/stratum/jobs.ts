/**
 * Job Manager Module
 *
 * Creates and manages mining jobs from block templates.
 * Computes prePoWHash for PoW validation.
 */

import { EventEmitter } from 'events';
import type { BlockTemplate, BlockHeader, Block } from '../network/types';
import type { IRawHeader } from 'kaspa-wasm';
import { ShareValidator, type JobInfo, type VerifiedSolution } from './shares';
import { PowValidator, bitsToTarget } from './pow';
import { getErrorMessage } from '../utils/errors';
import logger from '../utils/logger';

export interface StratumJob {
  jobId: string;
  prePoWHash: string;
  timestamp: bigint;
  target: string;
  bits: number;
  cleanJobs: boolean;
}

export class JobManager extends EventEmitter {
  private currentJobId = 0;
  private currentJob: StratumJob | null = null;
  private readonly shareValidator: ShareValidator;
  private readonly powValidator: PowValidator;

  constructor() {
    super();
    this.shareValidator = new ShareValidator();
    this.powValidator = new PowValidator();
  }

  /**
   * Enable multi-instance mode (Redis job cache)
   */
  enableMultiInstance(): void {
    this.shareValidator.enableMultiInstance();
  }

  /**
   * Create new job from block template
   */
  createJob(template: BlockTemplate, cleanJobs = true): StratumJob {
    // Mark old jobs as stale
    if (cleanJobs) {
      this.shareValidator.markAllStale();
    }

    // Prevent overflow after 4B jobs (wrap around)
    this.currentJobId = (this.currentJobId + 1) % 0xFFFFFFFF;
    const jobId = this.currentJobId.toString(16).padStart(8, '0');

    // Compute prePoWHash from header
    const prePoWHash = this.computePrePoWHash(template.block.header);
    const bits = template.block.header.bits;
    const target = this.bitsToTargetHex(bits);

    const job: StratumJob = {
      jobId,
      prePoWHash,
      timestamp: template.block.header.timestamp,
      target,
      bits,
      cleanJobs,
    };

    // Register for validation
    const jobInfo: JobInfo = {
      prePoWHash,
      bits,
      timestamp: template.block.header.timestamp,
      isStale: false,
      template: template.block,
    };
    this.shareValidator.registerJob(jobId, jobInfo);

    this.currentJob = job;

    logger.debug(
      `New job created (jobId: ${jobId}, daaScore: ${template.block.header.daaScore.toString()}, prePoWHash: ${prePoWHash.substring(0, 16)}...)`
    );

    return job;
  }

  /** Reconstruct only the template whose pre-PoW hash was actually validated. */
  resolveSolvedBlock(jobId: string, solution: VerifiedSolution, current?: Block): Block | undefined {
    for (const block of [this.shareValidator.getJob(jobId)?.template, current]) {
      if (block && this.computePrePoWHash(block.header) === solution.prePoWHash) {
        return { ...block, header: { ...block.header, nonce: solution.nonce, timestamp: solution.timestamp } };
      }
    }
    return undefined;
  }

  /**
   * Get current job
   */
  getCurrentJob(): StratumJob | null {
    return this.currentJob;
  }

  /**
   * Get share validator
   */
  getShareValidator(): ShareValidator {
    return this.shareValidator;
  }

  /**
   * Get PoW validator
   */
  getPowValidator(): PowValidator {
    return this.powValidator;
  }

  /**
   * Mark a specific job as stale
   */
  markJobStale(jobId: string): void {
    this.shareValidator.markStale(jobId);
  }

  /**
   * Mark all jobs as stale
   */
  markAllJobsStale(): void {
    this.shareValidator.markAllStale();
  }

  /**
   * Apply a received stale notification without publishing it again.
   */
  markJobsStaleLocally(jobId: string | null): void {
    this.shareValidator.markStaleLocally(jobId);
  }

  /**
   * Compute prePoWHash from block header.
   *
   * prePoWHash is the hash of the header without nonce and timestamp,
   * used as input for kHeavyHash PoW computation.
   */
  private computePrePoWHash(header: BlockHeader): string {
    try {
      // Convert BlockHeader to IRawHeader for WASM
      const rawHeader = this.blockHeaderToRaw(header);
      return this.powValidator.computePrePoWHash(rawHeader);
    } catch (error) {
      const message = getErrorMessage(error);
      logger.error(`Failed to compute prePoWHash: ${message}`);
      throw error;
    }
  }

  /**
   * Convert internal BlockHeader to IRawHeader for WASM.
   */
  private blockHeaderToRaw(header: BlockHeader): IRawHeader {
    return {
      version: header.version,
      parentsByLevel: header.parentsByLevel,
      hashMerkleRoot: header.hashMerkleRoot,
      acceptedIdMerkleRoot: header.acceptedIdMerkleRoot,
      utxoCommitment: header.utxoCommitment,
      timestamp: header.timestamp,
      bits: header.bits,
      nonce: header.nonce,
      daaScore: header.daaScore,
      blueWork: header.blueWork,
      blueScore: header.blueScore,
      pruningPoint: header.pruningPoint,
    };
  }

  private bitsToTargetHex(bits: number): string {
    return bitsToTarget(bits).toString(16).padStart(64, '0');
  }
}
