/**
 * Exact monetary amounts.
 *
 * The API sends every sompi amount as a canonical base-10 string (e.g.
 * "2900000000000000000"), because MAX_SOMPI (29e9 KAS * 1e8) is larger than
 * Number.MAX_SAFE_INTEGER. Parse once with parseSompi, compute with BigInt and
 * render with formatSompi. Never convert these values to Number.
 */

export const SOMPI_PER_KAS = 100_000_000n;
const KAS_DECIMALS = 8;
const U64_MAX = 18_446_744_073_709_551_615n;
const CANONICAL_U64 = /^(0|[1-9][0-9]*)$/;

/** Parses a canonical unsigned decimal string (as sent by the API). Throws on anything else. */
export function parseSompi(value: string): bigint {
  if (typeof value !== "string" || !CANONICAL_U64.test(value)) {
    throw new Error(`Invalid sompi amount: ${JSON.stringify(value)}`);
  }
  const parsed = BigInt(value);
  if (parsed > U64_MAX) {
    throw new Error(`Sompi amount exceeds u64: ${value}`);
  }
  return parsed;
}

export interface FormatSompiOptions {
  /** Minimum fraction digits (default 0, trailing zeros are trimmed down to this). */
  minDecimals?: number;
  /** Maximum fraction digits, 0-8 (default 8). Rounds half away from zero. */
  maxDecimals?: number;
  /** Insert "," thousands separators in the integer part (default false). */
  group?: boolean;
  /** Prefix non-negative values with "+" (default false). */
  signed?: boolean;
}

/** Formats a sompi amount as KAS using exact BigInt arithmetic. Negative values (deltas) are supported. */
export function formatSompi(value: bigint, options: FormatSompiOptions = {}): string {
  const { minDecimals = 0, maxDecimals = KAS_DECIMALS, group = false, signed = false } = options;
  if (maxDecimals < 0 || maxDecimals > KAS_DECIMALS || minDecimals < 0 || minDecimals > maxDecimals) {
    throw new RangeError("Invalid decimals for formatSompi");
  }

  const negative = value < 0n;
  let abs = negative ? -value : value;
  if (maxDecimals < KAS_DECIMALS) {
    const unit = 10n ** BigInt(KAS_DECIMALS - maxDecimals);
    abs = ((abs + unit / 2n) / unit) * unit;
  }

  const whole = (abs / SOMPI_PER_KAS).toString();
  let fraction = (abs % SOMPI_PER_KAS).toString().padStart(KAS_DECIMALS, "0").replace(/0+$/, "");
  fraction = fraction.padEnd(minDecimals, "0");

  const integerPart = group ? whole.replace(/\B(?=(\d{3})+(?!\d))/g, ",") : whole;
  const sign = negative && abs > 0n ? "-" : signed ? "+" : "";
  return `${sign}${integerPart}${fraction ? `.${fraction}` : ""}`;
}

/** A transaction's output sum from a live event, or null (shown as unknown) when the event has no valid total. */
export function formatOutputTotal(sompi: string | null | undefined): string | null {
  if (typeof sompi !== "string" || !CANONICAL_U64.test(sompi) || BigInt(sompi) > U64_MAX) return null;
  return formatSompi(BigInt(sompi), { group: true, maxDecimals: 2 });
}

/**
 * Lossy KAS value as a JS number, ONLY for display-side approximations that are
 * inherently floating point (fiat conversion, chart geometry). Never use it for
 * sums, comparisons or text rendering of an amount.
 */
export function sompiToApproxKas(value: bigint): number {
  return Number(value / SOMPI_PER_KAS) + Number(value % SOMPI_PER_KAS) / Number(SOMPI_PER_KAS);
}
