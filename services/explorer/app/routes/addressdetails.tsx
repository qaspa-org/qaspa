import { Accepted, NotAccepted } from "../Accepted";
import Coinbase from "../Coinbase";
import ErrorMessage from "../ErrorMessage";
import IconMessageBox from "../IconMessageBox";
import KasLink from "../KasLink";
import LoadingMessage from "../LoadingMessage";
import PageSelector from "../PageSelector";
import PageTable from "../PageTable";
import Spinner from "../Spinner";
import Tooltip, { TooltipDisplayMode } from "../Tooltip";
import AccountBalanceWallet from "../assets/account_balance_wallet.svg";
import ArrowRight from "../assets/arrow-right.svg";
import Info from "../assets/info.svg";
import Kaspa from "../assets/kaspa.svg";
import { MarketDataContext } from "../context/MarketDataProvider";
import { useAddressBalance } from "../hooks/useAddressBalance";
import { useAddressNames } from "../hooks/useAddressNames";
import { useAddressTxCount } from "../hooks/useAddressTxCount";
import { useAddressUtxos } from "../hooks/useAddressUtxos";
import { useIndexState } from "../hooks/useIndexState";
import { useTransactions } from "../hooks/useTransactions";
import FooterHelper from "../layout/FooterHelper";
import { isStealthAddress } from "../utils/address";
import { INDEX_STATE_TEXT } from "../utils/indexState";
import { isValidKaspaAddressSyntax } from "../utils/kaspa";
import { formatSompi, parseSompi, sompiToApproxKas } from "../utils/sompi";
import type { Route } from "./+types/addressdetails";
import type { AxiosError } from "axios";
import dayjs from "dayjs";
import localeData from "dayjs/plugin/localeData";
import localizedFormat from "dayjs/plugin/localizedFormat";
import relativeTime from "dayjs/plugin/relativeTime";
import numeral from "numeral";
import React, { useContext, useEffect, useState } from "react";
import { NavLink, useLocation } from "react-router";

dayjs().locale("en");
dayjs.extend(relativeTime);
dayjs.extend(localeData);
dayjs.extend(localizedFormat);

export async function loader({ params }: Route.LoaderArgs) {
  const address = params.address;

  if (!isValidKaspaAddressSyntax(address))
    throw new Response(`Kaspa address ${address} doesn't follow the kaspa address schema.`, { status: 400 });

  return { address };
}

export function meta({ params }: Route.LoaderArgs) {
  return [
    { title: `Kaspa Address ${params.address} | Kaspa Explorer` },
    {
      name: "description",
      content: "Check Kaspa address details. View transaction history, balance, and associated blocks.",
    },
    { name: "keywords", content: "Kaspa address, transactions, wallet balance, blockchain address lookup" },
  ];
}

export default function Addressdetails({ loaderData }: Route.ComponentProps) {
  const location = useLocation();
  const address = loaderData.address;

  // Check if this is a stealth address
  if (isStealthAddress(address)) {
    return <StealthAddressInfo address={address} />;
  }

  const {
    data,
    isLoading: isLoadingAddressBalance,
    isError: balanceFailed,
    error: balanceError,
  } = useAddressBalance(address);
  const { state: indexStatus } = useIndexState();
  const { data: utxoData, isLoading: isLoadingUtxoData } = useAddressUtxos(address);
  const { data: txCount, isLoading: isLoadingTxCount } = useAddressTxCount(address);
  const { data: addressNames } = useAddressNames();
  const marketData = useContext(MarketDataContext);
  const [beforeAfter, setBeforeAfter] = useState<number[]>([0, 0]);
  const [currentPage, setCurrentPage] = useState<number>(1);

  const [expand, setExpand] = useState<string[]>([]);

  useEffect(() => {
    setBeforeAfter([0, 0]); // Reset beforeAfter state
    setCurrentPage(1); // Reset currentPage state
    setExpand([]); // Reset expand state when address changes
  }, [address]);

  // fetch transactions with resolve_previous_outpoints set to "light"
  const { data: txData } = useTransactions(
    loaderData.address,
    10,
    currentPage === 1 ? 0 : beforeAfter[0],
    currentPage === 1 ? 0 : beforeAfter[1],
    "",
    "light",
  );

  const pageChange = (page: number) => {
    // FIRST = 0,
    // LAST = 3,
    // PREVIOUS = 2,
    // NEXT = 1,
    if (page === 0) {
      setBeforeAfter([0, 0]);
      setCurrentPage(1);
    } else if (page === 1) {
      setBeforeAfter([txData?.nextBefore ?? 0, 0]);
      setCurrentPage((currentPage) => currentPage + 1);
    } else if (page === 2) {
      setBeforeAfter([0, txData?.nextAfter ?? 0]);
      setCurrentPage((currentPage) => currentPage - 1);
    } else if (page === 3) {
      setBeforeAfter([0, 1]);
      setCurrentPage(Math.ceil((txCount?.total ?? 0) / 10));
    }
  };

  const transactions = txData?.transactions || [];

  if (!loaderData.address) return <LoadingMessage>Loading address...</LoadingMessage>;

  const isTabActive = (tab: string) => {
    const params = new URLSearchParams(location.search);
    if (tab === "transactions" && params.get("tab") === null) return true;
    return params.get("tab") === tab;
  };

  // A balance is shown only from an actual response: an error is never displayed as zero, and a zero is labelled
  // verified only when the index is ready for the expected chain.
  const unsupportedAddress = balanceFailed && (balanceError as AxiosError | null)?.response?.status === 400;
  const balanceSompi = parseSompi(data?.balance ?? "0");
  const balance = formatSompi(balanceSompi, { group: true, minDecimals: 2 });
  const LoadingSpinner = () => <Spinner className="h-5 w-5" />;

  return (
    <>
      <div className="relative flex w-full flex-col rounded-4xl bg-white dark:bg-slate-800 p-4 text-left text-black dark:text-gray-100 sm:p-8">
        <div className="flex flex-row items-center text-2xl sm:col-span-2">
          <AccountBalanceWallet className="mr-2 h-8 w-8" />
          <span>Address details</span>
        </div>

        <span className="mt-4 mb-0">Balance</span>

        {balanceFailed ? (
          <span className="text-red-600 dark:text-red-400" data-testid="balance-state">
            {unsupportedAddress
              ? "Unsupported or malformed address for this network."
              : "Balance unavailable: the indexer could not be reached."}
          </span>
        ) : !isLoadingAddressBalance ? (
          <span className="flex flex-row items-center text-[32px]" data-testid="balance">
            {balance.split(".")[0]}.
            <span className="self-end pb-[0.4rem] text-2xl">{balance.split(".")[1] ?? "00"}</span>
            <Kaspa className="fill-primary ml-1 h-8 w-8" />
          </span>
        ) : (
          <LoadingSpinner />
        )}
        {!balanceFailed && !isLoadingAddressBalance && indexStatus !== "ready" && indexStatus !== "loading" && (
          <span className="ml-1 text-amber-600 dark:text-amber-400" data-testid="balance-state">
            Not verified: {INDEX_STATE_TEXT[indexStatus]}
          </span>
        )}
        {balanceFailed ? null : !isLoadingAddressBalance ? (
          <span className="ml-1 text-gray-500 dark:text-gray-400">
            {numeral(sompiToApproxKas(balanceSompi) * (marketData?.price || 0)).format("$0,0.00")}
          </span>
        ) : (
          <LoadingSpinner />
        )}
        {/*horizontal rule*/}
        <div className={`my-4 h-[1px] bg-gray-100 dark:bg-slate-700 sm:col-span-2`} />

        <div className="grid grid-cols-1 gap-x-14 gap-y-2 sm:grid-cols-[auto_1fr]">
          <FieldName name="Address" infoText="A unique Kaspa address used to send and receive funds." />
          <FieldValue value={<KasLink linkType="address" copy qr to={loaderData.address} />} />
          {addressNames && addressNames[loaderData.address] && (
            <>
              <FieldName name="Address Label" infoText="A label assigned to this address." />
              <FieldValue
                value={
                  <span className="bg-accent-yellow rounded-full px-2 min-h-5 py-0.5 text-center text-nowrap text-alert">
                    {addressNames[loaderData.address]}
                  </span>
                }
              />
            </>
          )}
          <FieldName name="Transactions" infoText="Total number of transactions involving this address." />
          <FieldValue value={!isLoadingTxCount && txCount ? numeral(txCount.total).format("0,") : <LoadingSpinner />} />
          <FieldName name="UTXOs" infoText="Unspent, available outputs available at this address." />
          <FieldValue
            value={!isLoadingUtxoData && utxoData ? numeral(utxoData.length).format("0,") : <LoadingSpinner />}
          />
        </div>
      </div>

      <div className="flex w-full flex-col gap-x-18 gap-y-6 rounded-4xl bg-white dark:bg-slate-800 p-4 text-left text-black dark:text-gray-100 sm:p-8">
        <div className="mr-auto flex w-auto flex-row items-center justify-around gap-x-1 rounded-full bg-gray-50 dark:bg-slate-700 p-1 px-1">
          <NavLink
            to={`/addresses/${loaderData.address}?tab=transactions`}
            preventScrollReset={true}
            className={() =>
              `rounded-full px-4 py-1.5 hover:cursor-pointer hover:bg-white dark:hover:bg-slate-600 ${isTabActive("transactions") ? "bg-white dark:bg-slate-600" : ""}`
            }
          >
            Transactions
          </NavLink>
          <NavLink
            to={`/addresses/${loaderData.address}?tab=utxos`}
            preventScrollReset={true}
            className={() =>
              `rounded-full px-4 py-1.5 hover:cursor-pointer hover:bg-white dark:hover:bg-slate-600 ${isTabActive("utxos") ? "bg-white dark:bg-slate-600" : ""}`
            }
          >
            UTXOs
          </NavLink>
        </div>

        {isTabActive("transactions") && (
          <div className="w-full">
            {transactions && transactions.length > 0 ? (
              <>
                <PageTable
                  alignTop
                  headers={["Timestamp", "ID", "From", "", "To", "Amount", "Status"]}
                  className="w-full md:text-sm lg:text-base"
                  additionalClassNames={{
                    2: "md:w-40 lg:w-50",
                    4: "md:w-40 lg:w-50",
                    3: "hidden md:table-cell",
                  }}
                  rows={(transactions || []).map((transaction) => [
                    <Tooltip
                      message={dayjs(transaction.block_time).format("MMM D, YYYY h:mm A")}
                      display={TooltipDisplayMode.Hover}
                    >
                      {dayjs(transaction.block_time).fromNow()}
                    </Tooltip>,
                    <KasLink shorten linkType="transaction" link to={transaction.transaction_id} mono />,
                    (transaction.inputs || []).length > 0 ? (
                      <ul className="leading-tight">
                        {(transaction.inputs || [])
                          .slice(0, !expand.includes(transaction.transaction_id) ? 5 : undefined)
                          .map(
                            (input, inputIndex) =>
                              input.previous_outpoint_address && (
                                <li
                                  key={`${input.previous_outpoint_hash}-${input.previous_outpoint_index}-${inputIndex}`}
                                >
                                  <KasLink
                                    link={input.previous_outpoint_address !== loaderData.address}
                                    linkType="address"
                                    to={input.previous_outpoint_address}
                                    shorten
                                    resolveName
                                    mono
                                  />
                                </li>
                              ),
                          )}
                        {(transaction.inputs || []).length > 5 && !expand.includes(transaction.transaction_id) && (
                          <span
                            className="text-link cursor-pointer hover:underline"
                            onClick={() => setExpand((expand) => expand.concat(transaction.transaction_id))}
                          >
                            Show more (+{(transaction.inputs?.length ?? 0) - 5})
                          </span>
                        )}
                      </ul>
                    ) : (
                      <Coinbase />
                    ),
                    <ArrowRight className="inline h-4 w-4" />,
                    <ul className="leading-tight">
                      {(transaction.outputs || []).map((output, outputIndex) => (
                        <li key={`${output.script_public_key_address ?? "unknown"}-${outputIndex}`}>
                          {output.script_public_key_address ? (
                            <KasLink
                              linkType="address"
                              to={output.script_public_key_address}
                              link={loaderData.address !== output.script_public_key_address}
                              shorten
                              resolveName
                              mono
                            />
                          ) : (
                            <span className="text-gray-400 dark:text-gray-500 italic">Unknown</span>
                          )}
                        </li>
                      ))}
                    </ul>,
                    <>
                      {formatSompi(
                        (transaction.inputs || []).reduce(
                          (acc, input) =>
                            acc -
                            (loaderData.address === (input.previous_outpoint_address || "")
                              ? parseSompi(input.previous_outpoint_amount ?? "0")
                              : 0n),
                          0n,
                        ) +
                          (transaction.outputs || []).reduce(
                            (acc, output) =>
                              acc +
                              (loaderData.address === output.script_public_key_address
                                ? parseSompi(output.amount)
                                : 0n),
                            0n,
                          ),
                        { group: true, minDecimals: 2, signed: true },
                      )}
                      <span className="text-gray-500 dark:text-gray-400 text-nowrap"> KAS</span>
                    </>,
                    <span className="text-sm">{transaction.is_accepted ? <Accepted /> : <NotAccepted />}</span>,
                  ])}
                />
                <div className="ms-auto me-5 flex flex-row justify-center items-center">
                  {!isLoadingTxCount && (
                    <PageSelector
                      currentPage={currentPage}
                      totalPages={Math.ceil((txCount?.total ?? 0) / 10)}
                      onPageChange={pageChange}
                    />
                  )}
                </div>
              </>
            ) : (
              <IconMessageBox
                icon="data"
                title="No Transactions"
                description="This address doesn't have any transactions at the moment."
              />
            )}
          </div>
        )}

        {isTabActive("utxos") && (
          <>
            {(utxoData?.length ?? 0) > 0 ? (
              <>
                <PageTable
                  rows={(utxoData?.slice(0, 50) || []).map((utxo) => [
                    utxo.utxoEntry.blockDaaScore,
                    <KasLink linkType="transaction" to={utxo.outpoint.transactionId} link />,
                    utxo.outpoint.index,
                    formatSompi(parseSompi(utxo.utxoEntry.amount ?? "0"), { group: true, minDecimals: 2 }) + " KAS",
                  ])}
                  headers={["Block DAA Score", "Transaction ID", "Index", "Amount"]}
                />
                {utxoData?.slice(0, 50).length === 50 && (
                  <div className="me-auto ms-auto">
                    There are more than 50 UTXOs for this address, which are not displayed.
                  </div>
                )}
              </>
            ) : (
              <IconMessageBox
                icon="data"
                title="No UTXOs"
                description="This address doesn't have any UTXOs at the moment."
              />
            )}
          </>
        )}
      </div>
      <FooterHelper icon={AccountBalanceWallet}>
        <span className="">
          An address is a unique identifier on the blockchain used to send, receive, and store assets or data. It holds
          balances and interacts with the network securely.
        </span>
      </FooterHelper>
    </>
  );
}

const FieldName = ({ name, infoText }: { name: string; infoText?: string }) => (
  <div className="flex flex-row items-start fill-gray-500 dark:fill-gray-400 text-gray-500 dark:text-gray-400 sm:col-start-1">
    <div className="flex flex-row items-center">
      <Tooltip message={infoText || ""} display={TooltipDisplayMode.Hover} multiLine>
        <Info className="h-4 w-4" />
      </Tooltip>
      <span className="ms-1">{name}</span>
    </div>
  </div>
);

const FieldValue = ({ value }: { value: string | React.ReactNode }) => <span>{value}</span>;

// Stealth address info page
function StealthAddressInfo({ address }: { address: string }) {
  return (
    <>
      <div className="flex w-full flex-col rounded-4xl bg-white dark:bg-slate-800 p-4 text-left text-black dark:text-gray-100 sm:p-8">
        <div className="flex flex-row items-center gap-3 text-2xl mb-4">
          <AccountBalanceWallet className="h-8 w-8" />
          <span>Stealth Address</span>
          <span className="px-3 py-1 rounded-full text-sm font-bold text-white bg-gradient-to-r from-purple-600 to-purple-500">
            PRIVATE
          </span>
        </div>

        <div className="p-4 bg-gray-50 dark:bg-slate-700 rounded-lg mb-4">
          <code className="text-sm break-all font-mono">{address}</code>
        </div>

        <div className="p-6 bg-purple-50 dark:bg-purple-900/30 rounded-lg border border-purple-200 dark:border-purple-800">
          <h2 className="text-xl font-semibold text-purple-800 dark:text-purple-300 mb-4">Privacy Notice</h2>
          <p className="text-purple-700 dark:text-purple-400 mb-4">
            This is a <strong>stealth address</strong>. By design, stealth addresses provide receiver privacy and cannot
            be publicly tracked.
          </p>
          <ul className="list-disc list-inside text-purple-700 dark:text-purple-400 space-y-2 mb-4">
            <li>Balance and transaction history are not publicly visible</li>
            <li>Only the owner with the scan key can identify their transactions</li>
            <li>This is a privacy feature, not a limitation</li>
          </ul>
          <p className="text-purple-600 dark:text-purple-400 text-sm">
            To view your transactions, use a wallet that supports stealth address scanning with your private scan key.
          </p>
        </div>

        <div className="mt-6 p-4 bg-gray-50 dark:bg-slate-700 rounded-lg">
          <h3 className="font-semibold text-gray-700 dark:text-gray-300 mb-3">About Stealth Addresses</h3>
          <p className="text-gray-600 dark:text-gray-400 text-sm">
            Stealth addresses use cryptographic techniques to generate unique one-time addresses for each transaction.
            The sender can send funds using only the stealth address, while the recipient scans the blockchain using
            their private scan key to find payments intended for them.
          </p>
        </div>
      </div>

      <FooterHelper icon={AccountBalanceWallet}>
        <span>
          Stealth addresses provide enhanced privacy by making it impossible to link incoming payments to a public
          address. They are a key component of Qaspa&apos;s privacy features.
        </span>
      </FooterHelper>
    </>
  );
}

// Error boundary for React Router
export function ErrorBoundary() {
  return <ErrorMessage>An error occurred while loading this address. Please try again later.</ErrorMessage>;
}
