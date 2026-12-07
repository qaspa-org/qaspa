import { useQuery } from "@tanstack/react-query";
import { api } from "../api/http";

export const useAddressUtxos = (address: string) =>
  useQuery({
    queryKey: ["utxos", { address }],
    queryFn: async () => {
      const { data } = await api.get(`/addresses/${address}/utxos`);
      const utxos = (data.utxos || []) as Utxo[];
      return utxos.sort((a, b) => {
        const scoreA = a.utxoEntry.blockDaaScore || 0;
        const scoreB = b.utxoEntry.blockDaaScore || 0;
        return scoreB - scoreA;
      });
    },
    enabled: !!address,
  });

export interface Utxo {
  outpoint: {
    transactionId: string;
    index: number;
  };
  utxoEntry: {
    amount: string; // sompi, canonical decimal string
    scriptPublicKey: { version: number; scriptPublicKey: string }; // actual output script, hex
    scriptType: string;
    blockDaaScore: number;
    isCoinbase: boolean;
  };
}
