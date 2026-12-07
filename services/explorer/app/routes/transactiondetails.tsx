import { displayAcceptance } from "../Accepted";
import Coinbase from "../Coinbase";
import ErrorMessage from "../ErrorMessage";
import IconMessageBox from "../IconMessageBox";
import KasLink from "../KasLink";
import LoadingMessage from "../LoadingMessage";
import PageTable from "../PageTable";
import Tooltip, { TooltipDisplayMode } from "../Tooltip";
import InfoIcon from "../assets/info.svg";
import Kaspa from "../assets/kaspa.svg";
import Swap from "../assets/swap.svg";
import Transaction from "../assets/transaction.svg";
import { MarketDataContext } from "../context/MarketDataProvider";
import { useTransactionById } from "../hooks/useTransactionById";
import { useTransactionCount } from "../hooks/useTransactionCount";
import { useVirtualChainBlueScore } from "../hooks/useVirtualChainBlueScore";
import FooterHelper from "../layout/FooterHelper";
import { isStealthAddress } from "../utils/address";
import { formatSompi, parseSompi, sompiToApproxKas } from "../utils/sompi";
import type { Route } from "./+types/transactiondetails";
import dayjs from "dayjs";
import localeData from "dayjs/plugin/localeData";
import localizedFormat from "dayjs/plugin/localizedFormat";
import relativeTime from "dayjs/plugin/relativeTime";
import numeral from "numeral";
import { useContext, useMemo } from "react";
import { NavLink, useLocation } from "react-router";

dayjs().locale("en");
dayjs.extend(relativeTime);
dayjs.extend(localeData);
dayjs.extend(localizedFormat);

export async function loader({ params }: Route.LoaderArgs) {
  const transactionId = params.transactionId as string;
  return { transactionId };
}

export function meta({ params }: Route.LoaderArgs) {
  return [
    { title: `Kaspa Transaction ${params.transactionId} | Kaspa Explorer` },
    {
      name: "description",
      content: "Explore Kaspa transaction. View sender, recipient, amount, status, and associated blocks and more.",
    },
    {
      name: "keywords",
      content: "Kaspa transaction, transaction ID, blockchain transfer, sender, receiver, transaction status",
    },
  ];
}

export default function TransactionDetails({ loaderData }: Route.ComponentProps) {
  const location = useLocation();
  const isTabActive = (tab: string) => (new URLSearchParams(location.search).get("tab") || "general") === tab;
  const { virtualChainBlueScore } = useVirtualChainBlueScore();

  const { data: transaction, isLoading, isError } = useTransactionById(loaderData.transactionId);
  const marketData = useContext(MarketDataContext);

  if (isLoading) {
    return <LoadingMessage>Fetching transaction details...</LoadingMessage>;
  }

  // type guard transaction
  if (isError || !transaction) {
    return (
      <ErrorMessage>
        The requested transaction could not be found. Please verify the transaction ID and try again.
      </ErrorMessage>
    );
  }

  const confirmations = (virtualChainBlueScore ?? 0) - (transaction?.accepting_block_blue_score || 0);
  const transactionSum = (transaction?.outputs ?? []).reduce((sum, output) => sum + parseSompi(output.amount), 0n);
  const displayKAS = (x: bigint) => formatSompi(x, { group: true, minDecimals: 2 });
  const displaySum = displayKAS(transactionSum);
  // An input whose previous output is not indexed has no known amount: the input sum and fee are then unknown,
  // never computed as if that input were zero.
  const inputs = transaction?.inputs ?? [];
  const inputSum: bigint | null = inputs.every((input) => input.previous_outpoint_amount != null)
    ? inputs.reduce((sum, input) => sum + parseSompi(input.previous_outpoint_amount!), 0n)
    : null;

  // Memoize unique addresses to avoid recreating Set on every render
  // Filter out undefined/null addresses
  const uniqueInputAddresses = useMemo(
    () => [
      ...new Set(
        (transaction.inputs ?? [])
          .map((input) => input.previous_outpoint_address)
          .filter((addr): addr is string => Boolean(addr)),
      ),
    ],
    [transaction.inputs],
  );

  const { regularAddresses, stealthOutputs } = useMemo(() => {
    const outputs = transaction.outputs ?? [];
    const stealthOutputs = outputs.filter((o) => o.stealth_data || !o.script_public_key_address);
    const regularAddresses = [
      ...new Set(
        outputs
          .filter((o) => o.script_public_key_address && !o.stealth_data)
          .map((o) => o.script_public_key_address)
          .filter((addr): addr is string => Boolean(addr)),
      ),
    ];
    return { regularAddresses, stealthOutputs };
  }, [transaction.outputs]);

  const blockTime = dayjs(transaction?.block_time);

  const feeSompi = inputSum === null ? null : inputSum - transactionSum;

  return (
    <>
      <div className="flex w-full flex-col rounded-4xl bg-white dark:bg-slate-800 p-4 text-left text-black dark:text-gray-100 sm:p-8">
        <div className="flex flex-row items-center text-2xl sm:col-span-2">
          <Swap className="mr-2 h-8 w-8" />
          <span>Transaction details</span>
        </div>

        <span className="mt-4 mb-0">Transfer details</span>

        <span className="flex flex-row items-center text-[32px]">
          {displaySum.split(".")[0]}.
          <span className="self-end pb-[0.4rem] text-2xl">{displaySum.split(".")[1] ?? "00"}</span>
          <Kaspa className="fill-primary ml-1 h-8 w-8" />
        </span>
        <span className="ml-1 text-gray-500 dark:text-gray-400">
          {numeral(sompiToApproxKas(transactionSum) * (marketData?.price || 0)).format("$0,0.00")}
        </span>
        {/*horizontal rule*/}
        <div className={`my-4 h-[1px] bg-gray-100 dark:bg-slate-700 sm:col-span-2`} />

        <div className="grid grid-cols-1 gap-x-14 gap-y-2 sm:grid-cols-[auto_1fr]">
          <FieldName name="From" infoText="The (input) address(es) that sent KAS in this transaction." />
          <FieldValue
            value={
              <ul>
                {transaction.inputs && uniqueInputAddresses.length > 0 ? (
                  uniqueInputAddresses.map((addr) => (
                    <li key={addr}>
                      <KasLink linkType="address" copy link to={addr} />
                    </li>
                  ))
                ) : (
                  <li>
                    <Coinbase />
                  </li>
                )}
              </ul>
            }
          />
          <FieldName name="To" infoText="The (output) address(es) where the QAS in this transaction were sent to." />
          <FieldValue
            value={
              <ul>
                {transaction.outputs ? (
                  <>
                    {regularAddresses.map((addr) => (
                      <li key={addr}>
                        <KasLink linkType="address" copy link to={addr!} resolveName />
                      </li>
                    ))}
                    {stealthOutputs.length > 0 && (
                      <li className="flex items-center gap-2">
                        <span className="px-2 py-0.5 rounded text-xs font-bold text-white bg-gradient-to-r from-purple-600 to-purple-500">
                          STEALTH
                        </span>
                        <span className="text-gray-500 dark:text-gray-400 text-sm">
                          {stealthOutputs.length} private output{stealthOutputs.length > 1 ? "s" : ""}
                        </span>
                      </li>
                    )}
                  </>
                ) : (
                  <span>No output addresses</span>
                )}
              </ul>
            }
          />
        </div>
      </div>

      <div className="flex w-full flex-col gap-x-18 gap-y-6 rounded-4xl bg-white dark:bg-slate-800 p-4 text-left text-black dark:text-gray-100 sm:p-8">
        <div className="mr-auto flex w-auto flex-row items-center justify-around gap-x-1 rounded-full bg-gray-50 dark:bg-slate-700 p-1 px-1">
          <NavLink
            to={`/transactions/${loaderData.transactionId}?tab=general`}
            preventScrollReset={true}
            className={() =>
              `rounded-full px-4 py-1.5 hover:cursor-pointer hover:bg-white dark:hover:bg-slate-600 ${isTabActive("general") ? "bg-white dark:bg-slate-600" : ""}`
            }
          >
            General information
          </NavLink>
          <NavLink
            to={`/transactions/${loaderData.transactionId}?tab=inputs`}
            preventScrollReset={true}
            className={() =>
              `rounded-full px-4 py-1.5 hover:cursor-pointer hover:bg-white dark:hover:bg-slate-600 ${isTabActive("inputs") ? "bg-white dark:bg-slate-600" : ""}`
            }
          >
            Inputs
          </NavLink>
          <NavLink
            to={`/transactions/${loaderData.transactionId}?tab=outputs`}
            preventScrollReset={true}
            className={() =>
              `rounded-full px-4 py-1.5 hover:cursor-pointer hover:bg-white dark:hover:bg-slate-600 ${isTabActive("outputs") ? "bg-white dark:bg-slate-600" : ""}`
            }
          >
            Outputs
          </NavLink>
        </div>

        {isTabActive("general") && transaction && (
          <div className="grid w-full grid-cols-1 gap-x-18 gap-y-2 rounded-4xl bg-white dark:bg-slate-800 text-left text-nowrap text-black dark:text-gray-100 sm:grid-cols-[auto_1fr]">
            <FieldName name="Transaction ID" infoText="The unique identifier of this transaction." />
            <FieldValue value={<KasLink copy to={transaction.transaction_id} linkType="transaction" />} />
            <FieldName
              name="Subnetwork ID"
              infoText="The Subnetwork ID is an identifier for transactions. It's used to group mining and regular transactions."
            />
            <FieldValue value={transaction.subnetwork_id} />
            <FieldName
              name="Status"
              infoText="Displays whether the transaction was accepted by the protocol and how many confirmations it has so far."
            />

            <FieldValue value={displayAcceptance(transaction.is_accepted, confirmations)} />
            {/*horizontal rule*/}
            <div className={`my-4 h-[1px] bg-gray-100 dark:bg-slate-700 sm:col-span-2`} />
            <FieldName name="Hash" infoText="Hash calculated from the transaction data." />
            <FieldValue value={transaction.hash} />
            <FieldName
              name="Compute mass"
              infoText="The computed mass / weight of a transaction. It's used to determine the fee of a transaction."
            />

            <FieldValue value={inputSum === 0n ? 0 : transaction.mass} />
            {/*horizontal rule*/}
            <div className={`my-4 h-[1px] bg-gray-100 dark:bg-slate-700 sm:col-span-2`} />
            <FieldName name="Block hashes" infoText="Blocks, in which this transaction was included." />
            <FieldValue
              value={transaction.block_hash.map((blockHash) => (
                <div key={blockHash}>
                  <KasLink linkType="block" link to={blockHash} />
                </div>
              ))}
            />
            <FieldName name="Block time" infoText="Timestamp, when the transaction was included in a block." />
            <FieldValue
              value={
                <>
                  <div className="flex flex-col">
                    <span>{blockTime.fromNow()}</span>
                    <span className="text-gray-500 dark:text-gray-400">{blockTime.format("ll LTS")}</span>
                  </div>
                </>
              }
            />
            <FieldName
              name="Accepting block hash"
              infoText="Block hash of a chain block, which accepted this transaction."
            />
            <FieldValue
              value={
                transaction.accepting_block_hash ? (
                  <KasLink link linkType="block" to={transaction.accepting_block_hash} />
                ) : (
                  "Transaction is not accepted."
                )
              }
            />
            {transaction.payload && (
              <>
                <FieldName name="Payload" infoText="Payload data, which is used for miners to transmit miner's data." />
                <FieldValue
                  className="rounded-lg bg-gray-50 dark:bg-slate-700 px-1 py-2 font-mono text-wrap break-all"
                  value={transaction.payload}
                />
              </>
            )}
            {(transaction.inputs || []).length > 0 && (
              <>
                <div className={`my-4 h-[1px] bg-gray-100 dark:bg-slate-700 sm:col-span-2`} />
                <FieldName
                  name="Transaction fee"
                  infoText="Fee for this transaction which goes to miners as reward. It is the total output amount minus the total input amount."
                />
                <FieldValue
                  value={
                    <>
                      {feeSompi === null ? (
                        <span className="text-gray-500 dark:text-gray-400">unknown (previous output not indexed)</span>
                      ) : (
                        <>
                          <span>{formatSompi(feeSompi)}</span>
                          <span className="text-gray-500 dark:text-gray-400 text-nowrap"> KAS</span>
                          <div className="text-gray-500 dark:text-gray-400">
                            {numeral((sompiToApproxKas(feeSompi) * (marketData?.price || 0)).toFixed(6)).format(
                              "$0,0.00[000000]",
                            )}
                          </div>
                        </>
                      )}
                    </>
                  }
                />
              </>
            )}
          </div>
        )}

        {isTabActive("inputs") && (
          <>
            {transaction.inputs && transaction.inputs.length > 0 ? (
              <div className="text-nowrap">
                <PageTable
                  rows={transaction.inputs.map((input) => {
                    return [
                      input.sig_op_count,
                      <span className="text-wrap">{input.signature_script}</span>,
                      <>
                        <KasLink linkType="transaction" link shorten to={input.previous_outpoint_hash} />
                        {` #${input.previous_outpoint_index}`}
                      </>,
                      <KasLink linkType="address" shorten link to={input.previous_outpoint_address} />,
                      <>
                        {input.previous_outpoint_amount == null ? (
                          <span className="text-gray-400 dark:text-gray-500 italic" data-testid="input-amount-unknown">
                            unknown (previous output not indexed)
                          </span>
                        ) : (
                          <>
                            <span className="text-nowrap">
                              {displayKAS(parseSompi(input.previous_outpoint_amount)).split(".")[0]}.
                              <span className="self-end pb-[0.4rem]">
                                {displayKAS(parseSompi(input.previous_outpoint_amount)).split(".")[1] ?? "00"}
                              </span>
                            </span>
                            <span className="text-gray-500 dark:text-gray-400 text-nowrap"> KAS</span>
                          </>
                        )}
                      </>,
                    ];
                  })}
                  headers={[
                    "Sig Op Count",
                    "Signature Script",
                    <span className="text-nowrap">Outpoint ID & Index</span>,
                    "Outpoint Address",
                    "Amount",
                  ]}
                />
              </div>
            ) : (
              <div className="w-full flex flex-col items-center justify-center">
                <IconMessageBox icon="data" title="No inputs" description="This transaction has no inputs." />
              </div>
            )}
          </>
        )}

        {isTabActive("outputs") && transaction.outputs && transaction.outputs.length > 0 && (
          <PageTable
            headers={["Index", "Type", "Script Public Key", "Script Public Key Address", "Amount"]}
            rows={transaction.outputs.map((output) => {
              const isStealth = output.stealth_data || !output.script_public_key_address;
              return [
                output.index || "0",
                <span className="text-nowrap">
                  {isStealth ? (
                    <span className="px-2 py-0.5 rounded text-xs font-bold text-white bg-gradient-to-r from-purple-600 to-purple-500">
                      STEALTH
                    </span>
                  ) : (
                    output.script_public_key_type
                  )}
                </span>,
                isStealth && output.stealth_data ? (
                  <Tooltip message={`View Tag: ${output.stealth_data.view_tag}`} display={TooltipDisplayMode.Hover}>
                    <span className="font-mono text-xs text-purple-600">
                      R: {output.stealth_data.ephemeral_pubkey.slice(0, 12)}...
                    </span>
                  </Tooltip>
                ) : (
                  output.script_public_key
                ),
                isStealth ? (
                  <span className="text-gray-500 dark:text-gray-400 italic">Private (stealth)</span>
                ) : (
                  <KasLink linkType="address" to={output.script_public_key_address!} link resolveName />
                ),
                <span className="text-nowrap">
                  <span>
                    {displayKAS(parseSompi(output.amount)).split(".")[0]}.
                    <span className="self-end pb-[0.4rem]">
                      {displayKAS(parseSompi(output.amount)).split(".")[1] ?? "00"}
                    </span>
                  </span>
                  <span className="text-gray-500 dark:text-gray-400 text-nowrap"> KAS</span>
                </span>,
              ];
            })}
          />
        )}
      </div>
      <FooterHelper icon={Transaction}>
        A transaction is a cryptographically signed command that modifies the blockchain's state. Block explorers
        monitor and display the details of every transaction within the network.
      </FooterHelper>
    </>
  );
}

const FieldName = ({ name, infoText, className }: { name: string; infoText?: string; className?: string }) => (
  <div
    className={`flex flex-row items-start fill-gray-500 dark:fill-gray-400 text-gray-500 dark:text-gray-400 sm:col-start-1 ${className ? className : ""}`}
  >
    <div className="flex flex-row items-center">
      <Tooltip message={infoText || ""} display={TooltipDisplayMode.Hover} multiLine>
        <InfoIcon className="h-4 w-4" />
      </Tooltip>
      <span className="ms-1">{name}</span>
    </div>
  </div>
);

const FieldValue = ({ value, className }: { value: string | React.ReactNode; className?: string }) => (
  <span className={`text-wrap break-all ${className}`}>{value}</span>
);

// Error boundary for React Router
export function ErrorBoundary() {
  return <ErrorMessage>An error occurred while loading this transaction. Please try again later.</ErrorMessage>;
}
