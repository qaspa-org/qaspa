import KasLink from "../KasLink";
import PageTable from "../PageTable";
import { api } from "../api/http";
import type { TransactionData } from "../hooks/useTransactionById";
import { txKind } from "../utils/qaspa";
import { parseSompi } from "../utils/sompi";
import { Amount } from "./Amount";
import { AcceptanceTag, TxKindTag } from "./Tag";
import { useQuery } from "@tanstack/react-query";

/** The feed uses one stable key per chain, rather than changing keys with every new block. */
export function LatestTransactions({ identity, current }: { identity: string | undefined; current: boolean }) {
  const query = useQuery({
    queryKey: ["transactions", "latest", identity],
    enabled: !!identity,
    queryFn: async ({ signal }) => {
      const { data: blocks } = await api.get<{ hash: string }[]>("/blocks", { params: { limit: 4 }, signal });
      const ids = await Promise.all(blocks.slice(0, 4).map(async ({ hash }) =>
        (await api.get<{ verboseData: { transactionIds: string[] } }>(`/blocks/${hash}`, { signal })).data.verboseData.transactionIds
      ));
      const transactionIds = [...new Set(ids.flat())].slice(0, 8);
      if (!transactionIds.length) return [];
      const { data } = await api.post<TransactionData[]>("/transactions/search", { transactionIds }, {
        params: { resolve_previous_outpoints: "light" }, signal,
      });
      // A partially indexed batch must not replace the last complete feed.
      const byId = new Map(data.map((tx) => [tx.transaction_id, tx]));
      if (transactionIds.some((id) => !byId.has(id))) throw new Error("Latest transactions are not indexed yet");
      return transactionIds.map((id) => byId.get(id)!).map((tx) => ({
        id: tx.transaction_id,
        kind: txKind(tx),
        amount: tx.outputs === null ? null : tx.outputs.reduce((sum, output) => sum + parseSompi(output.amount), 0n),
        accepted: tx.is_accepted,
      }));
    },
    refetchInterval: 5000,
    staleTime: 3000,
  });
  const rows = identity ? query.data : undefined;

  return (
    <section className="min-w-0 rounded-4xl bg-white p-4 sm:p-8 dark:bg-slate-800" data-testid="latest-transactions">
      <div className="mb-2 flex flex-wrap items-baseline justify-between gap-2">
        <h2 className="text-xl">Latest transactions</h2>
        <span data-testid="latest-transactions-state" className="text-xs text-gray-500 dark:text-gray-400">
          {!identity ? "Network unverified" : !rows ? (query.isError ? "Unavailable · retrying" : "Loading…") : !current || query.isError ? "Last loaded · updating" : query.isFetching ? "Updating…" : "Recent indexed blocks"}
        </span>
      </div>
      {rows?.length ? (
        <PageTable
          className="w-full"
          headers={["Transaction", "Type", "Output total", "Status"]}
          rowKeys={rows.map((t) => t.id)}
          rows={rows.map((t) => [
            <KasLink linkType="transaction" link shorten mono to={t.id} />,
            <TxKindTag kind={t.kind} />,
            t.amount === null ? "Unavailable" : <Amount sompi={t.amount} />,
            <AcceptanceTag accepted={t.accepted} />,
          ])}
        />
      ) : rows ? <p className="text-sm text-gray-500 dark:text-gray-400">No indexed transactions in the recent window.</p> : null}
    </section>
  );
}
