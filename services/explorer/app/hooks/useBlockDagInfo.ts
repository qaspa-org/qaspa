import { useQuery } from "@tanstack/react-query";
import { api } from "../api/http";
import type { BlockDagInfo } from "../api/qaspa-api-client";

export const useBlockdagInfo = () =>
  useQuery({
    queryKey: ["blockdagInfo"],
    queryFn: async () => {
      const { data } = await api.get("/info/blockdag");
      return data as BlockDagInfo;
    },
    refetchInterval: 20000,
    staleTime: Infinity,
  });
