import { AxiosError } from "axios";

/** The live feed shows a block at once, the index stores it a few seconds later. */
const ATTEMPTS = 8;
export const NOT_INDEXED_RETRY_MS = 1000;

/** The page of a block or a transaction opened from the live feed: "not found" may only mean "not indexed yet". */
export function isNotIndexedYet(failureCount: number, error: unknown): boolean {
  return error instanceof AxiosError && error.response?.status === 404 && failureCount < ATTEMPTS;
}
