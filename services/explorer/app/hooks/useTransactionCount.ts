import { useQuery } from "@tanstack/react-query";
import { api } from "../api/http";

/** The current UTC date, YYYY-MM-DD: the day the API counts by. */
export const utcDate = (now = Date.now()) => new Date(now).toISOString().slice(0, 10);

/** Accepted transactions of the current UTC day so far, with the date they were counted for. */
export const useTransactionCount = () =>
  useQuery({
    queryKey: ["transactionCount"],
    queryFn: async () => {
      const date = utcDate();
      const { data } = await api.get<{ regular: number; coinbase: number }>(`/transactions/count/${date}`);
      return { date, regular: data.regular, coinbase: data.coinbase };
    },
    // the API counts the whole day on every request
    refetchInterval: 5 * 60_000,
  });
