import { useQuery } from "@tanstack/react-query";
import { api } from "../api/http";

export const useAddressBalance = (address: string) =>
  useQuery({
    queryKey: ["addresses", { address }],
    queryFn: async () => {
      const { data } = await api.get(`/addresses/${address}/balance`);
      return data as AddressBalance;
    },
    enabled: !!address,
  });

export interface AddressBalance {
  address: string;
  balance: string; // sompi, canonical decimal string
}
