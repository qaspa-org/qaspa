import type { ShareResult } from './shares';
import type { ShareRecordPhase } from './redis-rate-limiter';

interface ShareHandling {
  claim(hash: string): Promise<boolean>;
  record(valid: boolean, phase: ShareRecordPhase): string | null | Promise<string | null>;
  submitBlock(): Promise<void>;
  blockError(error: unknown): void;
}

export interface ShareOutcome {
  error?: string;
  disconnect: boolean;
}

/** Deliver network work independently, then account for one admitted share verdict. */
export async function handleValidatedShare(result: ShareResult, handling: ShareHandling): Promise<ShareOutcome> {
  if (result.isBlock) {
    void handling.submitBlock().catch((error: unknown) => handling.blockError(error));
  }

  const admissionError = await handling.record(true, 'rate');
  if (admissionError) return { error: admissionError, disconnect: true };

  let error = result.valid ? undefined : result.error;
  // A block solution below the share difficulty earns no share credit, but it is honest work:
  // counting it as invalid would ban miners that find blocks while the network difficulty is low.
  let honest = false;
  if (result.valid || result.isBlock) {
    honest = await handling.claim(result.hash);
    if (!honest) error = 'Duplicate share';
  }

  const protectionError = await handling.record(honest, 'verdict');
  if (protectionError) return { error: protectionError, disconnect: true };
  return { error, disconnect: false };
}
