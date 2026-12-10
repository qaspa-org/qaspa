import KasLink from "./KasLink";
import PageTable from "./PageTable";
import { api } from "./api/http";
import { Amount } from "./components/Amount";
import { AcceptanceTag, IndexTag, TxKindTag } from "./components/Tag";
import SearchBox from "./header/SearchBox";
import { useBlocks } from "./hooks/useBlocks";
import { useHashrate } from "./hooks/useHashrate";
import { useIncomingBlocks } from "./hooks/useIncomingBlocks";
import { useIndexState } from "./hooks/useIndexState";
import type { TransactionData } from "./hooks/useTransactionById";
import Card from "./layout/Card";
import { balanceLabel, REFRESHING_TEXT } from "./utils/indexState";
import { knownProfile, networkKind, txKind } from "./utils/qaspa";
import { parseSompi } from "./utils/sompi";
import { useQuery } from "@tanstack/react-query";
import dayjs from "dayjs";
import relativeTime from "dayjs/plugin/relativeTime";
import numeral from "numeral";
import { useState } from "react";

dayjs.extend(relativeTime);

const Unavailable = ({ why }: { why: string }) => (
  <span className="text-gray-500 dark:text-gray-400" title={why}>
    Unavailable
  </span>
);
const count = (n: number | undefined, why: string) =>
  n === undefined ? <Unavailable why={why} /> : numeral(n).format("0,0");

/** Every number here comes from the API or the node (via /ready); what is not reported is shown as unavailable. */
const Dashboard = () => {
  const [search, setSearch] = useState("");
  const { state, ready, current } = useIndexState();
  const { data: blocks } = useBlocks(6);
  const { data: hashrate } = useHashrate();
  const { blocksPerSecond } = useIncomingBlocks();
  const coverage = ready?.coverage;
  const name = coverage?.network_name;
  const profile = knownProfile(coverage);
  // The indexed supply is the sum of indexed unspent outputs: shown only when a balance would be verified too, and
  // only once it was answered after /ready reported its current cursor.
  const fundsClaim = state === "ready" && balanceLabel(state, ready, 1n, true) === null;
  const { data: supply } = useQuery({
    queryKey: ["coinSupply"],
    queryFn: async () => (await api.get("/info/coinsupply")).data as { circulatingSompi: string },
    enabled: fundsClaim,
  });
  const supplyVerified = fundsClaim && current(["coinSupply"]);
  const newest = (blocks ?? []).slice(0, 4).map((b) => b.hash);
  const { data: latestTxs } = useQuery({
    queryKey: ["transactions", "latest", newest],
    enabled: newest.length > 0,
    queryFn: async () => {
      const ids = await Promise.all(
        newest.map(async (h) => (await api.get(`/blocks/${h}`)).data.verboseData.transactionIds as string[]),
      );
      const { data } = await api.post(
        "/transactions/search",
        { transactionIds: [...new Set(ids.flat())].slice(0, 8) },
        { params: { resolve_previous_outpoints: "light" } },
      );
      return data as TransactionData[];
    },
  });

  return (
    <>
      <div className="flex w-full flex-col gap-y-4 rounded-4xl bg-white px-4 py-8 sm:px-8 md:px-14 md:py-12 dark:bg-slate-800">
        <div className="flex flex-wrap items-center gap-3">
          <h1 className="text-3xl lg:text-[44px] dark:text-gray-100">Qaspa Explorer</h1>
          <IndexTag state={state} />
        </div>
        <span className="text-lg text-gray-600 dark:text-gray-300" data-testid="network-identity">
          {name
            ? `Qaspa ${networkKind(name)} · ${profile?.profile ?? `node network ${name}`}`
            : "Network not reported yet"}
        </span>
        <SearchBox value={search} onChange={setSearch} className="w-full py-3" />
      </div>

      <div className="grid w-full grid-cols-2 gap-2 rounded-4xl bg-white p-4 sm:p-8 lg:grid-cols-4 dark:bg-slate-800">
        <Card
          title="Node DAA score"
          value={count(coverage?.node_virtual_daa_score, "The API has no verified node connection.")}
          subtext="virtual, reported by the node"
        />
        <Card
          title="Indexed DAA score"
          value={count(coverage?.cursor_daa_score, "The index has no stored cursor.")}
          subtext="selected-chain cursor of the index"
        />
        <Card
          title="Blue score"
          value={count(blocks?.[0]?.blueScore, "No indexed blocks.")}
          subtext="newest indexed block"
        />
        <Card
          title="Blocks per second"
          value={
            blocksPerSecond > 0 ? (
              numeral(blocksPerSecond).format("0.00")
            ) : (
              <Unavailable why="No new block observed since this page opened." />
            )
          }
          subtext="observed while this page is open"
        />
        <Card
          title="Hashrate"
          value={
            hashrate?.available ? hashrate.hashrate_formatted : <Unavailable why="The API has no node estimate." />
          }
          subtext="node estimate"
        />
        <Card
          title="Coinbase maturity"
          value={profile ? `${profile.coinbaseMaturityDaa} DAA` : <Unavailable why="Unknown network profile." />}
          subtext={profile ? `${profile.profile} consensus parameter` : "unknown profile"}
        />
        <Card
          title="Block reward"
          value={<Unavailable why="The API does not report the current reward of this network." />}
          subtext="not reported by the API"
        />
        <Card
          title="Indexed supply"
          value={
            supplyVerified && supply ? (
              <Amount sompi={parseSompi(supply.circulatingSompi)} testId="indexed-supply" />
            ) : (
              <Unavailable why={fundsClaim ? REFRESHING_TEXT : "Shown only when the index is complete and current."} />
            )
          }
          subtext="sum of indexed unspent outputs"
        />
      </div>

      <div className="grid w-full grid-cols-1 gap-2 xl:grid-cols-2">
        <div className="rounded-4xl bg-white p-4 sm:p-8 dark:bg-slate-800">
          <h2 className="mb-2 text-xl">Latest blocks</h2>
          <PageTable
            className="w-full"
            headers={["Block", "Blue score", "Txs", "Time"]}
            rowKeys={(blocks ?? []).map((b) => b.hash)}
            rows={(blocks ?? []).map((b) => [
              <KasLink linkType="block" link shorten mono to={b.hash} />,
              numeral(b.blueScore).format("0,0"),
              b.txCount,
              dayjs(Number(b.timestamp)).fromNow(),
            ])}
          />
        </div>
        <div className="rounded-4xl bg-white p-4 sm:p-8 dark:bg-slate-800">
          <h2 className="mb-2 text-xl">Latest transactions</h2>
          <PageTable
            className="w-full"
            headers={["Transaction", "Type", "Amount", "Status"]}
            rowKeys={(latestTxs ?? []).map((t) => t.transaction_id)}
            rows={(latestTxs ?? []).map((t) => [
              <KasLink linkType="transaction" link shorten mono to={t.transaction_id} />,
              <TxKindTag kind={txKind(t)} />,
              <Amount sompi={(t.outputs ?? []).reduce((s, o) => s + parseSompi(o.amount), 0n)} />,
              <AcceptanceTag accepted={t.is_accepted} />,
            ])}
          />
        </div>
      </div>
    </>
  );
};

export default Dashboard;
