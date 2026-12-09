import { api } from "../api/http";
import { socket } from "../api/socket";
import { createRefreshCoalescer, indexState, type ReadyResponse } from "../utils/indexState";
import { useSocketRoom } from "./useSocketRoom";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo } from "react";

// Query keys holding indexed (PostgreSQL) state. Socket events are only hints to refetch these; they are never used as
// balances or history themselves.
const INDEXED_KEYS = new Set([
  "addresses",
  "utxos",
  "txCount",
  "transaction",
  "transactions",
  "transactionsCount",
  "block",
  "blocks",
  "topAddresses",
  "addressDistribution",
  "ready",
]);

export const useIndexState = () => {
  const query = useQuery({
    queryKey: ["ready"],
    queryFn: async () => {
      // 503 carries the reason; it is data here, not a transport error
      const { data } = await api.get("/ready", { validateStatus: (s) => s === 200 || s === 503 });
      return data as ReadyResponse;
    },
    refetchInterval: 15_000,
    staleTime: 0,
    retry: 1,
  });
  return { state: indexState(query.data, query.isError), ready: query.data };
};

/** Refetches indexed views after socket block events and after a reconnect (events missed while disconnected). */
export const useIndexRefresh = () => {
  const queryClient = useQueryClient();
  const coalescer = useMemo(
    () =>
      createRefreshCoalescer(() => {
        void queryClient.invalidateQueries({ predicate: (q) => INDEXED_KEYS.has(String(q.queryKey[0])) });
      }, 1500),
    [queryClient],
  );

  useSocketRoom({ room: "blocks", eventName: "new-block", onMessage: () => coalescer.hint() });

  useEffect(() => {
    const onConnect = () => coalescer.hint();
    socket.on("connect", onConnect);
    return () => {
      socket.off("connect", onConnect);
      coalescer.cancel();
    };
  }, [coalescer]);
};
