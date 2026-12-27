import numeral from "numeral";

export const RATE_WINDOW_MS = 30_000;
const MIN_OBSERVATION_MS = 3_000;

export type BlockRate =
  | { kind: "unavailable" } // the live feed is not connected
  | { kind: "measuring" } // connected too recently to say
  | { kind: "rate"; perSecond: number }; // zero: connected for a whole window without a block

/** Blocks received in the last `windowMs` of an uninterrupted connection, per second. Times are in ms. */
export function createRateMeter(windowMs = RATE_WINDOW_MS) {
  let since: number | null = null;
  let times: number[] = [];
  return {
    connected(now: number) {
      since = now;
      times = [];
    },
    disconnected() {
      since = null;
      times = [];
    },
    block(now: number) {
      if (since !== null) times.push(now);
    },
    read(now: number): BlockRate {
      if (since === null) return { kind: "unavailable" };
      times = times.filter((t) => t > now - windowMs);
      const observed = Math.min(now - since, windowMs);
      if (observed < MIN_OBSERVATION_MS || (times.length === 0 && observed < windowMs)) return { kind: "measuring" };
      return { kind: "rate", perSecond: (times.length * 1000) / observed };
    },
  };
}

export const BLOCK_RATE_TITLE = `Blocks per second (last ${RATE_WINDOW_MS / 1000} s)`;

export const blockRateText = (rate: BlockRate) =>
  rate.kind === "rate"
    ? numeral(rate.perSecond).format("0.0")
    : rate.kind === "measuring"
      ? "Measuring..."
      : "Unavailable";
