import { withSocialMeta } from "../utils/seo";
import ErrorMessage from "../ErrorMessage";
import KasLink from "../KasLink";
import LoadingMessage from "../LoadingMessage";
import PageTable from "../PageTable";
import Swap from "../assets/swap.svg";
import { Amount } from "../components/Amount";
import { Bytes, Field, Fields, Section } from "../components/Fields";
import { AcceptanceTag, MaturityTag, OutputTag, SpentTag, Tag, Tags, TxKindTag } from "../components/Tag";
import { useBlockById } from "../hooks/useBlockById";
import { useIndexState } from "../hooks/useIndexState";
import { useTransactionById } from "../hooks/useTransactionById";
import { isCoinbaseTx, knownProfile, maturity, outputKind, txKind } from "../utils/qaspa";
import { parseSompi } from "../utils/sompi";
import type { Route } from "./+types/transactiondetails";
import dayjs from "dayjs";
import localizedFormat from "dayjs/plugin/localizedFormat";
import relativeTime from "dayjs/plugin/relativeTime";

dayjs.extend(relativeTime);
dayjs.extend(localizedFormat);

export async function loader({ params }: Route.LoaderArgs) {
  return { transactionId: params.transactionId as string };
}

export function meta({ params }: Route.LoaderArgs) {
  return withSocialMeta([
    { title: `Transaction ${params.transactionId} | Qaspa Explorer` },
    { name: "description", content: "Qaspa transaction: type, acceptance, amounts, fee, inputs and outputs." },
  ]);
}

export default function TransactionDetails({ loaderData }: Route.ComponentProps) {
  const { data: transaction, isLoading, isError } = useTransactionById(loaderData.transactionId, { fresh: true });
  const { ready } = useIndexState();
  const coinbase = !!transaction && isCoinbaseTx(transaction);
  // a reward matures relative to the DAA score of the chain block that accepted it (its UTXO's block DAA score)
  const { data: acceptingBlock } = useBlockById(
    coinbase && transaction?.is_accepted ? (transaction.accepting_block_hash ?? "") : "",
  );

  if (isLoading) return <LoadingMessage>Fetching transaction details...</LoadingMessage>;
  if (isError || !transaction) {
    return (
      <ErrorMessage>
        The requested transaction could not be found. Please verify the transaction ID and try again.
      </ErrorMessage>
    );
  }

  const inputs = transaction.inputs ?? [];
  const outputs = transaction.outputs ?? [];
  const outputSum = outputs.reduce((sum, o) => sum + parseSompi(o.amount), 0n);
  // An input whose previous output is not indexed has no known amount: the fee is then unknown, never computed as if
  // that input were zero.
  const inputSum = inputs.every((i) => i.previous_outpoint_amount != null)
    ? inputs.reduce((sum, i) => sum + parseSompi(i.previous_outpoint_amount!), 0n)
    : null;
  const profile = knownProfile(ready?.coverage);
  const rewardMaturity =
    coinbase && transaction.is_accepted
      ? maturity(
          acceptingBlock ? Number(acceptingBlock.header.daaScore) : undefined,
          ready?.coverage?.node_virtual_daa_score,
          profile?.coinbaseMaturityDaa,
        )
      : undefined;
  const blockTime = dayjs(transaction.block_time);
  const fromAddresses = [...new Set(inputs.map((i) => i.previous_outpoint_address).filter(Boolean))];

  return (
    <>
      <div className="flex w-full flex-col gap-y-4 rounded-4xl bg-white p-4 text-left text-black sm:p-8 dark:bg-slate-800 dark:text-gray-100">
        <div className="flex flex-wrap items-center gap-2 text-2xl">
          <Swap className="h-8 w-8 dark:fill-gray-200" />
          <span>Transaction</span>
          <Tags>
            <TxKindTag kind={txKind(transaction)} />
            <AcceptanceTag accepted={transaction.is_accepted} testId="tx-status" />
            {rewardMaturity !== undefined && (
              <MaturityTag state={rewardMaturity} maturityDaa={profile?.coinbaseMaturityDaa} />
            )}
          </Tags>
        </div>
        <div className="text-3xl">
          <Amount sompi={outputSum} testId="tx-total" />
          <span className="ms-2 text-base whitespace-nowrap text-gray-500 dark:text-gray-400">total output</span>
        </div>

        <Fields>
          <Field name="Transaction ID" info="The unique identifier of this transaction.">
            <KasLink copy mono to={transaction.transaction_id} linkType="transaction" />
          </Field>
          <Field name="Fee" info="Total input amount minus total output amount; paid to the miner.">
            {coinbase ? (
              <span className="text-gray-500 dark:text-gray-400">None (mining reward)</span>
            ) : inputSum === null ? (
              <span className="text-gray-500 dark:text-gray-400">Unknown (a previous output is not indexed)</span>
            ) : (
              <Amount sompi={inputSum - outputSum} testId="tx-fee" />
            )}
          </Field>
          <Field name="From" info="Where the funds come from: the addresses of the spent outputs.">
            {coinbase ? (
              <span>New coins and fees paid to the miner</span>
            ) : (
              fromAddresses.map((a) => (
                <div key={a}>
                  <KasLink linkType="address" link mono to={a} />
                </div>
              ))
            )}
          </Field>
          <Field name="Accepting block" info="The selected-chain block that accepted this transaction.">
            {transaction.is_accepted && transaction.accepting_block_hash ? (
              <>
                <KasLink link mono linkType="block" to={transaction.accepting_block_hash} />
                <div className="text-gray-500 dark:text-gray-400">
                  blue score {transaction.accepting_block_blue_score}
                </div>
              </>
            ) : (
              <span>Transaction is not accepted.</span>
            )}
          </Field>
          <Field name="Included in" info="The blocks of the BlockDAG that contain this transaction.">
            {transaction.block_hash.map((h) => (
              <div key={h}>
                <KasLink linkType="block" link mono to={h} />
              </div>
            ))}
            <div className="text-gray-500 dark:text-gray-400">
              {blockTime.fromNow()} · {blockTime.format("ll LTS")}
            </div>
          </Field>
        </Fields>
      </div>

      <Section title={`Inputs (${inputs.length})`} testId="inputs">
        {coinbase ? (
          <span className="text-gray-500 dark:text-gray-400">No inputs: a mining reward creates new coins.</span>
        ) : (
          <PageTable
            className="w-full"
            alignTop
            headers={["#", "Spends", "Address", "Type", "Amount"]}
            rows={inputs.map((input, i) => [
              i,
              <span className="whitespace-nowrap">
                <KasLink linkType="transaction" link shorten mono to={input.previous_outpoint_hash} />
                {` #${input.previous_outpoint_index}`}
              </span>,
              <KasLink linkType="address" link mono to={input.previous_outpoint_address} />,
              input.previous_outpoint_resolved ? (
                <OutputTag output={input.previous_outpoint_resolved} />
              ) : (
                <Tag tone="neutral">Unknown</Tag>
              ),
              input.previous_outpoint_amount == null ? (
                <span className="text-gray-500" data-testid="input-amount-unknown">
                  Unknown (previous output not indexed)
                </span>
              ) : (
                <Amount sompi={parseSompi(input.previous_outpoint_amount)} />
              ),
            ])}
          />
        )}
      </Section>

      <Section title={`Outputs (${outputs.length})`} testId="outputs">
        <PageTable
          className="w-full"
          alignTop
          headers={["#", "Address", "Type and state", "Amount"]}
          rows={outputs.map((output) => [
            output.index,
            output.script_public_key_address ? (
              <KasLink linkType="address" link mono to={output.script_public_key_address} />
            ) : (
              <span className="text-gray-500 dark:text-gray-400">No address</span>
            ),
            <Tags>
              <OutputTag output={output} />
              {transaction.is_accepted && output.is_spent !== undefined && outputKind(output) !== "unknown" && (
                <SpentTag spent={output.is_spent} />
              )}
              {rewardMaturity !== undefined && !output.is_spent && (
                <MaturityTag state={rewardMaturity} maturityDaa={profile?.coinbaseMaturityDaa} />
              )}
            </Tags>,
            <Amount sompi={parseSompi(output.amount)} testId="output-amount" />,
          ])}
        />
      </Section>

      <details className="w-full rounded-4xl bg-white p-4 text-black sm:p-8 dark:bg-slate-800 dark:text-gray-100">
        <summary className="cursor-pointer text-xl">Details</summary>
        <div className="mt-4">
          <Fields>
            <Field name="Hash" info="Hash of the full transaction data.">
              {transaction.hash}
            </Field>
            <Field name="Subnetwork ID" info="Coinbase and native transactions use different subnetworks.">
              {transaction.subnetwork_id}
            </Field>
            <Field name="Compute mass" info="The mass the fee is computed from.">
              {transaction.mass}
            </Field>
            <Field name="Payload" info={coinbase ? "Miner data in a coinbase transaction." : "Opaque transaction data, not executable code."}>
              <span data-testid="transaction-payload">
                {transaction.payload_available !== true
                  ? "Not indexed"
                  : transaction.payload
                    ? <Bytes hex={transaction.payload} />
                    : "Empty"}
              </span>
            </Field>
            {inputs.map((input, i) => (
              <Field
                key={`in-${i}`}
                name={`Input ${i} signature script`}
                info={`Signature operations: ${input.sig_op_count}.`}
              >
                <Bytes hex={input.signature_script} />
              </Field>
            ))}
            {outputs.map((output) => (
              <Field
                key={`out-${output.index}`}
                name={`Output ${output.index} script`}
                info="Script version and script public key (hex)."
              >
                v{output.script_version ?? "?"} {output.script_public_key}
              </Field>
            ))}
          </Fields>
        </div>
      </details>
    </>
  );
}

export function ErrorBoundary() {
  return <ErrorMessage>An error occurred while loading this transaction. Please try again later.</ErrorMessage>;
}
