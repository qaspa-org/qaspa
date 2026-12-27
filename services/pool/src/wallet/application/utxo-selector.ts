/**
 * UTXO Selector
 *
 * Implements UTXO selection algorithms for transaction building.
 */

import { randomInt } from 'crypto';
import type {
  Utxo,
  UtxoSelectionOptions,
  UtxoSelectionResult,
  UtxoSelectionStrategy,
} from '../domain/wallet.interface';

// =============================================================================
// CONSTANTS
// =============================================================================

/**
 * Coinbase maturity - number of DAA scores before coinbase is spendable.
 * The value of the public networks: 100 seconds at 10 blocks per second.
 */
export const COINBASE_MATURITY = 1000n;

/**
 * Dust threshold - minimum output amount (in sompi)
 */
export const DUST_THRESHOLD = 546n;

/**
 * Default fee per output (in sompi)
 */
export const DEFAULT_FEE_PER_OUTPUT = 1000n;

/**
 * Base transaction fee (in sompi)
 */
export const BASE_TRANSACTION_FEE = 10000n;

// =============================================================================
// FILTERING UTILITIES
// =============================================================================

/**
 * Filter out immature coinbase UTXOs
 */
export function filterMatureCoinbase(
  utxos: Utxo[],
  currentDaaScore: bigint
): Utxo[] {
  return utxos.filter((utxo) => {
    if (!utxo.isCoinbase) {
      return true;
    }
    // Coinbase requires COINBASE_MATURITY confirmations
    return currentDaaScore - utxo.blockDaaScore >= COINBASE_MATURITY;
  });
}

/**
 * Filter out dust UTXOs
 */
export function filterDust(utxos: Utxo[]): Utxo[] {
  return utxos.filter((utxo) => utxo.amount >= DUST_THRESHOLD);
}

// =============================================================================
// SORTING STRATEGIES
// =============================================================================

/**
 * Sort UTXOs by amount (largest first)
 */
function sortByLargestFirst(utxos: Utxo[]): Utxo[] {
  return [...utxos].sort((a, b) => {
    if (a.amount > b.amount) return -1;
    if (a.amount < b.amount) return 1;
    return 0;
  });
}

/**
 * Sort UTXOs by amount (smallest first)
 */
function sortBySmallestFirst(utxos: Utxo[]): Utxo[] {
  return [...utxos].sort((a, b) => {
    if (a.amount < b.amount) return -1;
    if (a.amount > b.amount) return 1;
    return 0;
  });
}

/**
 * Shuffle UTXOs randomly (Fisher-Yates with crypto.randomInt)
 */
function shuffleRandom(utxos: Utxo[]): Utxo[] {
  const result = [...utxos];
  for (let i = result.length - 1; i > 0; i--) {
    const j = randomInt(i + 1);
    [result[i], result[j]] = [result[j], result[i]];
  }
  return result;
}

/**
 * Sort UTXOs based on strategy
 */
function sortByStrategy(utxos: Utxo[], strategy: UtxoSelectionStrategy): Utxo[] {
  switch (strategy) {
    case 'LARGEST_FIRST':
      return sortByLargestFirst(utxos);
    case 'SMALLEST_FIRST':
      return sortBySmallestFirst(utxos);
    case 'RANDOM':
      return shuffleRandom(utxos);
    default:
      return sortByLargestFirst(utxos);
  }
}

// =============================================================================
// SELECTION ALGORITHMS
// =============================================================================

/**
 * Simple greedy UTXO selection
 *
 * Selects UTXOs until target amount is reached.
 */
export function selectUtxosGreedy(
  utxos: Utxo[],
  options: UtxoSelectionOptions
): UtxoSelectionResult {
  const {
    strategy = 'LARGEST_FIRST',
    targetAmount,
    feeEstimate = BASE_TRANSACTION_FEE,
    maxUtxos = 500,
  } = options;

  if (utxos.length === 0) {
    return {
      utxos: [],
      totalAmount: 0n,
      changeAmount: 0n,
      success: false,
      error: 'No UTXOs available',
    };
  }

  // Calculate total required (target + fee)
  const totalRequired = targetAmount + feeEstimate;

  // Sort by strategy
  const sortedUtxos = sortByStrategy(utxos, strategy);

  // Select UTXOs
  const selected: Utxo[] = [];
  let totalSelected = 0n;

  for (const utxo of sortedUtxos) {
    if (selected.length >= maxUtxos) {
      break;
    }

    selected.push(utxo);
    totalSelected += utxo.amount;

    if (totalSelected >= totalRequired) {
      break;
    }
  }

  // Check if we have enough
  if (totalSelected < totalRequired) {
    return {
      utxos: selected,
      totalAmount: totalSelected,
      changeAmount: 0n,
      success: false,
      error: `Insufficient funds: have ${totalSelected.toString()}, need ${totalRequired.toString()}`,
    };
  }

  // Calculate change
  const changeAmount = totalSelected - totalRequired;

  return {
    utxos: selected,
    totalAmount: totalSelected,
    changeAmount,
    success: true,
  };
}

/**
 * Branch and Bound UTXO selection
 *
 * Tries to find exact match to avoid change outputs.
 * Falls back to greedy if no exact match found.
 */
export function selectUtxosBranchAndBound(
  utxos: Utxo[],
  options: UtxoSelectionOptions,
  maxIterations = 100000
): UtxoSelectionResult {
  const { targetAmount, feeEstimate = BASE_TRANSACTION_FEE } = options;
  const target = targetAmount + feeEstimate;

  // Sort by amount for deterministic behavior
  const sortedUtxos = sortByLargestFirst(utxos);
  const totalAvailable = sortedUtxos.reduce((sum, u) => sum + u.amount, 0n);

  if (totalAvailable < target) {
    return {
      utxos: [],
      totalAmount: 0n,
      changeAmount: 0n,
      success: false,
      error: `Insufficient funds: have ${totalAvailable.toString()}, need ${target.toString()}`,
    };
  }

  // BnB search with backtracking
  // Use object wrapper to avoid TypeScript narrowing issues with closures
  const state = {
    bestSelection: [] as Utxo[],
    // Use 2^64 as max waste - large enough for any realistic balance
    // (max BIGINT in PostgreSQL is ~9.2 * 10^18, 2^64 is ~1.8 * 10^19)
    bestWaste: 2n ** 64n,
    iterations: 0,
    found: false,
  };

  function search(
    index: number,
    currentSelection: Utxo[],
    currentSum: bigint,
    effectiveTarget: bigint
  ): void {
    if (state.iterations++ > maxIterations) {
      return;
    }

    // Found exact match or acceptable solution
    if (currentSum >= effectiveTarget) {
      const waste = currentSum - effectiveTarget;
      if (waste < state.bestWaste) {
        state.bestWaste = waste;
        state.bestSelection = [...currentSelection];
        state.found = true;
      }
      // Perfect match - stop early
      if (waste === 0n) {
        return;
      }
    }

    // Reached end of UTXOs
    if (index >= sortedUtxos.length) {
      return;
    }

    // Pruning: remaining UTXOs can't reach target
    const remaining = sortedUtxos.slice(index).reduce((s, u) => s + u.amount, 0n);
    if (currentSum + remaining < effectiveTarget) {
      return;
    }

    // Include current UTXO
    currentSelection.push(sortedUtxos[index]);
    search(index + 1, currentSelection, currentSum + sortedUtxos[index].amount, effectiveTarget);
    currentSelection.pop();

    // Exclude current UTXO
    search(index + 1, currentSelection, currentSum, effectiveTarget);
  }

  search(0, [], 0n, target);

  // If BnB found a good solution, use it
  if (state.found && state.bestSelection.length > 0) {
    const totalSelected = state.bestSelection.reduce((s, u) => s + u.amount, 0n);
    return {
      utxos: state.bestSelection,
      totalAmount: totalSelected,
      changeAmount: totalSelected - target,
      success: true,
    };
  }

  // Fall back to greedy
  return selectUtxosGreedy(utxos, options);
}

// =============================================================================
// MAIN SELECTOR
// =============================================================================

/**
 * Select UTXOs for transaction
 *
 * @param utxos - Available UTXOs
 * @param options - Selection options
 * @param useBranchAndBound - Use BnB algorithm (more optimal, slower)
 */
export function selectUtxos(
  utxos: Utxo[],
  options: UtxoSelectionOptions,
  useBranchAndBound = false
): UtxoSelectionResult {
  if (useBranchAndBound && utxos.length <= 50) {
    // BnB is only efficient for small UTXO sets
    return selectUtxosBranchAndBound(utxos, options);
  }
  return selectUtxosGreedy(utxos, options);
}

/**
 * Estimate fee for transaction
 *
 * @param inputCount - Number of inputs
 * @param outputCount - Number of outputs
 */
export function estimateTransactionFee(
  inputCount: number,
  outputCount: number
): bigint {
  // Rough estimate: base fee + per-input + per-output
  const perInputFee = 2000n;
  const perOutputFee = 1000n;

  return (
    BASE_TRANSACTION_FEE +
    BigInt(inputCount) * perInputFee +
    BigInt(outputCount) * perOutputFee
  );
}
