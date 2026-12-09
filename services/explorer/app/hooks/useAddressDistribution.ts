import { useQuery } from "@tanstack/react-query";
import { api } from "../api/http";

export const useAddressDistribution = () =>
  useQuery({
    queryKey: ["addressDistribution"],
    queryFn: async () => {
      const { data } = await api.get(`/addresses/distribution`);
      return data as AddressDistribution[];
    },
  });

export interface AddressDistribution {
  tiers: {
    tier: number;
    count: number;
    amount: string; // sompi, canonical decimal string
  }[];
  timestamp: number;
}
