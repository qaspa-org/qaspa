import { useQuery } from "@tanstack/react-query";
import { api } from "../api/http";
import type { CoinSupply } from "../api/qaspa-api-client";

export const useCoinSupply = () =>
  useQuery({
    queryKey: ["coinSupply"],
    queryFn: async () => {
      const { data } = await api.get("/info/coinsupply");
      return data as CoinSupply;
    },
    refetchInterval: 60000,
  });
