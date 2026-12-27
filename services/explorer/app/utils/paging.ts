import { indexStateText, INDEX_STATE_TEXT, REFRESHING_TEXT, type IndexState, type ReadyResponse } from "./indexState";

/** The largest offset the API serves (services/api httpserver.MaxOffset); it answers a larger one with this page. */
export const MAX_OFFSET = 100_000;

/** The number of pages that can be opened: at least one, and none beyond the API's largest offset. */
export const pageCount = (total: number, size: number) =>
  Math.min(Math.max(1, Math.ceil(total / size)), Math.floor(MAX_OFFSET / size) + 1);

export const pageOffset = (page: number, size: number) => (page - 1) * size;

/** The page a PageSelector button leads to: 0 first, 1 next, 2 previous, 3 last. */
export function movePage(page: number, button: number, pages: number): number {
  const target = [1, page + 1, page - 1, pages][button] ?? page;
  return Math.min(Math.max(1, target), pages);
}

/** The index's claim (services/indexer/rust/indexer/src/vars.rs) under which an empty list means "none". */
const COMPLETE = { address_history: "complete", current_funds: "indexed" };

export type ListState =
  | { kind: "loading" | "rows" | "verified_empty" }
  /** `rows`: an earlier answer is still shown. `invalid`: the API refused the address, retrying cannot help. */
  | { kind: "failed"; rows: boolean; invalid: boolean }
  /** The answer has no rows, but the index cannot confirm that there are none. */
  | { kind: "unverified_empty"; text: string };

/** What a paged address list may claim, from its query and the index state. */
export function listState(
  query: {
    data?: { total: number; rows: number };
    /** `data` belongs to another page and is kept only for its total */
    isPlaceholderData: boolean;
    isError: boolean;
    /** the browser is offline and the request waits for the network */
    isPaused: boolean;
    status?: number;
  },
  index: { state: IndexState; ready?: ReadyResponse; current: boolean },
  capability: keyof typeof COMPLETE,
): ListState {
  const { data } = query;
  const answered = !!data && !query.isPlaceholderData;
  if (query.isError || (query.isPaused && !answered))
    return { kind: "failed", rows: answered && data.rows > 0, invalid: query.status === 400 };
  if (!answered) return { kind: "loading" };
  if (data.rows > 0) return { kind: "rows" };
  if (data.total > 0) return { kind: "loading" }; // past the end: the list became shorter and the page moves back
  if (index.state !== "ready") return { kind: "unverified_empty", text: indexStateText(index.state, index.ready) };
  if (
    index.ready?.checks?.capabilities !== "ok" ||
    index.ready.coverage?.history_capabilities?.[capability] !== COMPLETE[capability]
  )
    return { kind: "unverified_empty", text: INDEX_STATE_TEXT.incomplete_history };
  return index.current ? { kind: "verified_empty" } : { kind: "unverified_empty", text: REFRESHING_TEXT };
}
