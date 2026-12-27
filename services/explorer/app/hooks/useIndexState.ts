import { api } from "../api/http";
import { socket } from "../api/socket";
import {
  atCheckpoint,
  CHECKPOINT_KEY,
  createChainGuard,
  createIndexRefresher,
  indexState,
  onIndexedAnswer,
  READY_QUERY,
  type IndexCheckpoint,
  type IndexState,
  type ReadyResponse,
} from "../utils/indexState";
import { useSocketRoom } from "./useSocketRoom";
import { skipToken, useQuery, useQueryClient, type QueryKey } from "@tanstack/react-query";
import { useEffect, useMemo, useReducer } from "react";

/**
 * The index state from /ready, and `current(queryKey)`: whether that indexed view answered after /ready reported its
 * current cursor (only then may it be shown as verified or current).
 */
export const useIndexState = () => {
  const queryClient = useQueryClient();
  const query = useQuery({
    ...READY_QUERY,
    queryFn: async () => {
      // 503 carries the reason; it is data here, not a transport error
      const { data } = await api.get("/ready", { validateStatus: (s) => s === 200 || s === 503 });
      return data as ReadyResponse;
    },
  });
  // written by the refresher (useIndexRefresh), never fetched
  const { data: checkpoint } = useQuery<IndexCheckpoint | null>({ queryKey: CHECKPOINT_KEY, queryFn: skipToken });
  // `current` reads answer counts: render again on every indexed answer, also one equal to the previous answer
  const [, answered] = useReducer((n: number) => n + 1, 0);
  useEffect(() => onIndexedAnswer(queryClient, answered), [queryClient]);
  const current = (queryKey: QueryKey) =>
    atCheckpoint(checkpoint, query.data, queryClient.getQueryCache().find({ queryKey, exact: true }));
  return { state: indexState(query.data, query.isError), ready: query.data, current };
};

/**
 * Refetches indexed views after socket block events, after a reconnect (events missed while disconnected), when
 * the index is ready again after an outage (`state`, from useIndexState) and when /ready reports a new cursor.
 * When the index belongs to another chain than before, the page is loaded again: that drops every cached answer and
 * request of the old chain, and fetches the build made for the new one, whose address prefix differs.
 */
export const useIndexRefresh = (state: IndexState, ready: ReadyResponse | undefined) => {
  const queryClient = useQueryClient();
  const refresher = useMemo(() => createIndexRefresher(queryClient), [queryClient]);
  const cursor = ready?.coverage?.cursor;

  const guard = useMemo(() => createChainGuard(() => window.location.reload()), []);

  useEffect(() => guard(ready), [guard, ready]);
  useEffect(() => refresher.onIndexState(state), [refresher, state]);
  useEffect(() => refresher.onCursor(cursor), [refresher, cursor]);

  useSocketRoom({ room: "blocks", eventName: "new-block", onMessage: refresher.onBlockEvent });

  useEffect(() => {
    socket.on("connect", refresher.onConnect);
    return () => {
      socket.off("connect", refresher.onConnect);
      refresher.cancel();
    };
  }, [refresher]);
};
