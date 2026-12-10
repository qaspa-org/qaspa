import { api } from "../api/http";
import { socket } from "../api/socket";
import { createIndexRefresher, indexState, type IndexState, type ReadyResponse } from "../utils/indexState";
import { useSocketRoom } from "./useSocketRoom";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo } from "react";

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

/**
 * Refetches indexed views after socket block events, after a reconnect (events missed while disconnected) and when
 * the index is ready again after an outage (`state`, from useIndexState).
 */
export const useIndexRefresh = (state: IndexState) => {
  const queryClient = useQueryClient();
  const refresher = useMemo(() => createIndexRefresher(queryClient), [queryClient]);

  useEffect(() => refresher.onIndexState(state), [refresher, state]);

  useSocketRoom({ room: "blocks", eventName: "new-block", onMessage: refresher.onBlockEvent });

  useEffect(() => {
    socket.on("connect", refresher.onConnect);
    return () => {
      socket.off("connect", refresher.onConnect);
      refresher.cancel();
    };
  }, [refresher]);
};
