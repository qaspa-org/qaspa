import type { ActivityTransaction } from "../../shared/live-ui/domain/snapshot";

export type RetainedPayout = { identity: string; id: string; sompi: string };

/** Retain the last accepted reward only for this chain, unless the index explicitly rejects it. */
export function reconcileMiningPayout(
  identity: string | undefined,
  previous: RetainedPayout | null,
  rows: readonly ActivityTransaction[] | undefined,
): RetainedPayout | null {
  if (!identity) return null;
  const retained = previous?.identity === identity ? previous : null;
  const latest = rows?.find(tx => tx.kind === "mining_reward" && tx.accepted === true && tx.outputTotalSompi !== null);
  if (latest && latest.outputTotalSompi !== null) {
    if (retained?.id === latest.id && retained.sompi === latest.outputTotalSompi) return retained;
    return { identity, id: latest.id, sompi: latest.outputTotalSompi };
  }
  if (retained && rows?.some(tx => tx.id === retained.id && tx.accepted === false)) return null;
  return retained;
}
