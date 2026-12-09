import { useQuery } from "@tanstack/react-query";
import { api } from "../api/http";

export const useTopAddresses = () =>
  useQuery({
    queryKey: ["topAddresses"],
    queryFn: async () => {
      const { data } = await api.get(`/addresses/top`);
      if (!Array.isArray(data) || data.length === 0) {
        return null;
      }
      return data[0] as TopAddresses;
    },
  });

interface TopAddresses {
  timestamp: number;
  ranking: {
    rank: number;
    address: string;
    amount: string; // sompi, canonical decimal string
  }[];
}
