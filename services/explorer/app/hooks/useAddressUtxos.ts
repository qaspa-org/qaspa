import { api } from "../api/http";
import { pageOffset } from "../utils/paging";
import { useAddressPage } from "./useAddressPage";

/** One page of an address's unspent outputs in the server's order, which is stable across pages: largest first. */
export const useAddressUtxos = (address: string, page: number, size: number) =>
  useAddressPage(["utxos", { address, page, size }], async () => {
    const { data } = await api.get(`/addresses/${address}/utxos`, {
      params: { limit: size, offset: pageOffset(page, size) },
    });
    return { rows: (data.utxos ?? []) as Utxo[], total: (data.total ?? 0) as number };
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
