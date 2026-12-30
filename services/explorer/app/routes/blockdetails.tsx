import { withSocialMeta } from "../utils/seo";
import ErrorMessage from "../ErrorMessage";
import KasLink from "../KasLink";
import LoadingMessage from "../LoadingMessage";
import PageTable from "../PageTable";
import { getBlockViewTags } from "../api/qaspa-api-client";
import Box from "../assets/box.svg";
import { Amount } from "../components/Amount";
import { Field, Fields, Section } from "../components/Fields";
import { AcceptanceTag, Tag, Tags, TxKindTag } from "../components/Tag";
import { useBlockById } from "../hooks/useBlockById";
import { useTransactionsSearch } from "../hooks/useTransactionsSearch";
import { STAGE_A_PRIVACY, txKind } from "../utils/qaspa";
import { parseSompi } from "../utils/sompi";
import type { Route } from "./+types/blockdetails";
import { useQuery } from "@tanstack/react-query";
import dayjs from "dayjs";
import localizedFormat from "dayjs/plugin/localizedFormat";
import relativeTime from "dayjs/plugin/relativeTime";
import { Link } from "react-router";

dayjs.extend(relativeTime);
dayjs.extend(localizedFormat);

export async function loader({ params }: Route.LoaderArgs) {
  return { blockId: params.blockId };
}

export function meta({ params }: Route.LoaderArgs) {
  return withSocialMeta([
    { title: `Block ${params.blockId} | Qaspa Explorer` },
    { name: "description", content: "Qaspa block: time, scores, BlockDAG links and transactions." },
  ]);
}

const BlockList = ({ hashes, empty }: { hashes?: string[]; empty: string }) =>
  hashes?.length ? (
    hashes.map((h) => (
      <div key={h}>
        <KasLink linkType="block" link mono to={h} />
      </div>
    ))
  ) : (
    <span className="text-gray-500 dark:text-gray-400">{empty}</span>
  );

export default function Blocks({ loaderData }: Route.ComponentProps) {
  const { data: block, isLoading, isError } = useBlockById(loaderData.blockId, { fresh: true });
  // Stage A only: stealth outputs of this block
  const { data: stealthData } = useQuery({
    queryKey: ["block-view-tags", loaderData.blockId],
    queryFn: () => getBlockViewTags(loaderData.blockId),
    enabled: STAGE_A_PRIVACY && !!loaderData.blockId,
  });
  const transactionIds = block?.verboseData.transactionIds || [];
  const { data: blockTransactions = [] } = useTransactionsSearch(
    transactionIds,
    "",
    "light",
    transactionIds.length > 0,
  );

  if (isLoading) return <LoadingMessage>Loading block</LoadingMessage>;
  if (isError || !block) {
    return (
      <ErrorMessage>
        Unable to load a block with hash
        <span className="text-gray-500 dark:text-gray-400"> {loaderData.blockId}</span>
      </ErrorMessage>
    );
  }

  const blockTime = dayjs(Number(block.header.timestamp || 0));
  const stealthCount = stealthData?.total_count ?? 0;

  return (
    <>
      <div className="flex w-full flex-col gap-y-4 rounded-4xl bg-white p-4 text-left text-black sm:p-8 dark:bg-slate-800 dark:text-gray-100">
        <div className="flex flex-wrap items-center gap-2 text-2xl">
          <Box className="h-8 w-8 dark:fill-gray-200" />
          <span>Block</span>
          <Tags>
            {block.verboseData.isChainBlock ? (
              <Tag tone="ok" tip="This block is on the selected chain and accepts the transactions of its merge set.">
                Chain block
              </Tag>
            ) : (
              <Tag tone="neutral" tip="This block is not on the selected chain; a chain block merges it.">
                Not a chain block
              </Tag>
            )}
          </Tags>
        </div>
        <Fields>
          <Field name="Block hash" info="A unique identifier for this block.">
            <KasLink linkType="block" copy mono to={loaderData.blockId} />
          </Field>
          <Field name="Time" info="The time set by the miner.">
            {blockTime.fromNow()}
            <span className="text-gray-500 dark:text-gray-400"> · {blockTime.format("ll LTS")}</span>
          </Field>
          <Field name="Blue score" info="The number of blue blocks in the past of this block.">
            {block.header.blueScore}
          </Field>
          <Field name="DAA score" info="The number of blocks (red and blue) in the past of this block.">
            {block.header.daaScore}
          </Field>
          <Field name="Transactions" info="Transactions included in this block.">
            {transactionIds.length}
          </Field>
          {block.extra?.minerAddress && (
            <Field name="Mined by" info="The payout address of the coinbase transaction.">
              <KasLink linkType="address" link mono to={block.extra.minerAddress} />
            </Field>
          )}
          <Field name="Parents" info="The blocks this block points to in the BlockDAG.">
            <BlockList hashes={block.header.parents?.[0]?.parentHashes} empty="No parents" />
          </Field>
          <Field name="Children" info="The known blocks that point to this block.">
            <BlockList hashes={block.verboseData.childrenHashes} empty="None yet" />
          </Field>
          {STAGE_A_PRIVACY && stealthCount > 0 && (
            <Field name="Stealth outputs" info="Stage A stealth outputs with view tags.">
              <Link to={`/blocks/${loaderData.blockId}/stealth`} className="text-link">
                {stealthCount} stealth output{stealthCount !== 1 ? "s" : ""}
              </Link>
            </Field>
          )}
        </Fields>
      </div>

      <Section title={`Transactions (${transactionIds.length})`} testId="block-transactions">
        <PageTable
          className="w-full"
          alignTop
          headers={["Transaction", "Type", "To", "Amount", "Status"]}
          rows={blockTransactions.map((tx) => [
            <KasLink linkType="transaction" to={tx.transaction_id} link shorten mono />,
            <TxKindTag kind={txKind(tx)} />,
            <ul>
              {tx.outputs?.map((o, i) => (
                <li key={i}>
                  {o.script_public_key_address ? (
                    <KasLink linkType="address" to={o.script_public_key_address} link shorten mono />
                  ) : (
                    <span className="text-gray-500">No address</span>
                  )}
                </li>
              ))}
            </ul>,
            <ul>
              {tx.outputs?.map((o, i) => (
                <li key={i}>
                  <Amount sompi={parseSompi(o.amount)} />
                </li>
              ))}
            </ul>,
            <AcceptanceTag accepted={tx.is_accepted} />,
          ])}
        />
      </Section>

      <details className="w-full rounded-4xl bg-white p-4 text-black sm:p-8 dark:bg-slate-800 dark:text-gray-100">
        <summary className="cursor-pointer text-xl">Details</summary>
        <div className="mt-4">
          <Fields>
            <Field name="Version" info="Block header version.">
              {block.header.version}
            </Field>
            <Field name="Bits" info="Compact difficulty target.">
              {block.header.bits}
            </Field>
            <Field name="Nonce" info="The proof-of-work nonce.">
              {block.header.nonce}
            </Field>
            <Field name="Blue work" info="Cumulative work of the blue past.">
              {block.header.blueWork}
            </Field>
            <Field name="Merkle root" info="Commitment to the block's transactions.">
              {block.header.hashMerkleRoot}
            </Field>
            <Field name="Accepted ID merkle root" info="Commitment to the accepted transaction IDs.">
              {block.header.acceptedIdMerkleRoot}
            </Field>
            <Field name="UTXO commitment" info="Commitment to the UTXO set.">
              {block.header.utxoCommitment}
            </Field>
            <Field name="Pruning point" info="The pruning point this block references.">
              <KasLink linkType="block" link mono to={block.header.pruningPoint || ""} />
            </Field>
            {block.extra?.minerInfo && (
              <Field name="Miner info" info="Free text from the miner.">
                {block.extra.minerInfo}
              </Field>
            )}
          </Fields>
        </div>
      </details>
    </>
  );
}

export function ErrorBoundary() {
  return <ErrorMessage>An error occurred while loading this block. Please try again later.</ErrorMessage>;
}
