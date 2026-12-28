import { withSocialMeta } from "../utils/seo";
import ErrorMessage from "../ErrorMessage";
import IconMessageBox from "../IconMessageBox";
import KasLink from "../KasLink";
import LoadingMessage from "../LoadingMessage";
import PageSelector from "../PageSelector";
import PageTable from "../PageTable";
import Spinner from "../Spinner";
import Tooltip, { TooltipDisplayMode } from "../Tooltip";
import AccountBalanceWallet from "../assets/account_balance_wallet.svg";
import Info from "../assets/info.svg";
import { Amount } from "../components/Amount";
import { AcceptanceTag, MaturityTag, OutputTag, Tag, Tags } from "../components/Tag";
import { parsePQAddress, isPQAddressCandidate } from "../crypto/pqAddress";
import { useAddressBalance } from "../hooks/useAddressBalance";
import { useAddressNames } from "../hooks/useAddressNames";
import { useAddressTxCount } from "../hooks/useAddressTxCount";
import { pageState } from "../hooks/useAddressPage";
import { useAddressUtxos } from "../hooks/useAddressUtxos";
import { useIndexState } from "../hooks/useIndexState";
import { useTransactions } from "../hooks/useTransactions";
import FooterHelper from "../layout/FooterHelper";
import { isStealthAddress } from "../utils/address";
import { balanceLabel } from "../utils/indexState";
import { isValidKaspaAddressSyntax } from "../utils/kaspa";
import { movePage, pageCount, type ListState } from "../utils/paging";
import { knownProfile, paymentSuiteLabel, maturity, STAGE_A_PRIVACY } from "../utils/qaspa";
import { formatSompi, parseSompi } from "../utils/sompi";
import type { Route } from "./+types/addressdetails";
import type { AxiosError } from "axios";
import dayjs from "dayjs";
import localeData from "dayjs/plugin/localeData";
import localizedFormat from "dayjs/plugin/localizedFormat";
import relativeTime from "dayjs/plugin/relativeTime";
import numeral from "numeral";
import React, { useEffect, useState } from "react";
import { NavLink, useLocation } from "react-router";

dayjs().locale("en");
dayjs.extend(relativeTime);
dayjs.extend(localeData);
dayjs.extend(localizedFormat);

export async function loader({ params }: Route.LoaderArgs) {
  const address = params.address;

  if (!isValidKaspaAddressSyntax(address))
    throw new Response(`${address} is not a valid Qaspa address.`, { status: 400 });

  // Compact PQ addresses are case-insensitive; compare and query the canonical (lowercase) form
  return { address: isPQAddressCandidate(address) ? (parsePQAddress(address)?.address ?? address) : address };
}

export function meta({ params }: Route.LoaderArgs) {
  return withSocialMeta([
    { title: `Address ${params.address} | Qaspa Explorer` },
    { name: "description", content: "Qaspa address: balance, accepted transactions and unspent outputs." },
  ]);
}

export default function Addressdetails(props: Route.ComponentProps) {
  // Two components, not an early return before hooks: the route stays mounted when the address param changes, so a
  // return here would change the hook count between renders (React error #310)
  const address = props.loaderData.address;
  return STAGE_A_PRIVACY && isStealthAddress(address) ? <StealthAddressInfo address={address} /> : <RegularAddressDetails {...props} />;
}

function RegularAddressDetails({ loaderData }: Route.ComponentProps) {
  const location = useLocation();
  const address = loaderData.address;

  const {
    data,
    isLoading: isLoadingAddressBalance,
    isError: balanceFailed,
    error: balanceError,
  } = useAddressBalance(address);
  const index = useIndexState();
  const { state: indexStatus, ready, current } = index;
  const { data: txCount, isError: txCountFailed } = useAddressTxCount(address);
  const { data: addressNames } = useAddressNames();
  const [txPage, setTxPage] = useAddressPageNumber(address);
  const [utxoPage, setUtxoPage] = useAddressPageNumber(address);

  const txQuery = useTransactions(address, txPage, TX_PAGE_SIZE);
  const utxoQuery = useAddressUtxos(address, utxoPage, UTXO_PAGE_SIZE);
  const txState = pageState(txQuery, ["transaction", { address, page: txPage, size: TX_PAGE_SIZE }], index, "address_history");
  const utxoState = pageState(utxoQuery, ["utxos", { address, page: utxoPage, size: UTXO_PAGE_SIZE }], index, "current_funds");
  const transactions = txQuery.data?.rows ?? [];
  const utxos = utxoQuery.data?.rows ?? [];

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
  const label = balanceLabel(indexStatus, ready, balanceSompi, current(["addresses", { address }]));
  const profile = knownProfile(ready?.coverage);
  const pqAddress = !unsupportedAddress && isPQAddressCandidate(address) && !!parsePQAddress(address, profile?.profile);
  const LoadingSpinner = () => <Spinner className="h-5 w-5" />;

  return (
    <>
      <div className="relative flex w-full flex-col rounded-4xl bg-white dark:bg-slate-800 p-4 text-left text-black dark:text-gray-100 sm:p-8">
        <div className="flex flex-row items-center text-2xl sm:col-span-2">
          <AccountBalanceWallet className="mr-2 h-8 w-8 dark:fill-gray-200" />
          <span className="me-2">Address</span>
          {pqAddress && (
            <Tag tone="pq" testId="address-kind" tip="A compact PQ payment address: it commits to a profile-specific ML-DSA public key.">
              PQ Address{paymentSuiteLabel(profile)}
            </Tag>
          )}
        </div>

        <span className="mt-4 mb-0">Balance</span>

        {balanceFailed ? (
          <span className="text-red-600 dark:text-red-400" data-testid="balance-state">
            {unsupportedAddress
              ? "Unsupported or malformed address for this network."
              : "Balance unavailable: the indexer could not be reached."}
          </span>
        ) : !isLoadingAddressBalance ? (
          <span className="text-[32px]">
            <Amount sompi={balanceSompi} testId="balance" />
          </span>
        ) : (
          <LoadingSpinner />
        )}
        {!balanceFailed &&
          !isLoadingAddressBalance &&
          label &&
          (label.kind === "verified_zero" ? (
            <span data-testid="balance-verified">
              <Tag tone="ok" tip={label.text}>Verified zero</Tag>
            </span>
          ) : (
            <span className="flex flex-wrap items-center gap-2" data-testid="balance-state" data-state={label.kind}>
              <Tag tone="warn">{label.kind === "stale" ? "Stale" : "Not verified"}</Tag>
              <span className="text-amber-700 dark:text-amber-300">{label.text.replace(/^[^:]*: /, "")}</span>
            </span>
          ))}
        {/*horizontal rule*/}
        <div className={`my-4 h-[1px] bg-gray-100 dark:bg-slate-700 sm:col-span-2`} />

        <div className="grid grid-cols-1 gap-x-14 gap-y-2 sm:grid-cols-[auto_1fr]">
          <FieldName name="Address" infoText="The address, as text. PQ addresses are long: they encode a 32-byte key commitment." />
          <FieldValue value={<KasLink linkType="address" copy qr mono to={loaderData.address} />} />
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
          <FieldValue value={txCount ? numeral(txCount.total).format("0,") : txCountFailed ? "Unavailable" : <LoadingSpinner />} />
          <FieldName name="UTXOs" infoText="Unspent, available outputs available at this address." />
          <FieldValue
            value={
              utxoQuery.data ? (
                numeral(utxoQuery.data.total).format("0,")
              ) : utxoState.kind === "failed" ? (
                "Unavailable"
              ) : (
                <LoadingSpinner />
              )
            }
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
            <AddressList
              state={txState}
              noun="transactions"
              page={txPage}
              size={TX_PAGE_SIZE}
              total={txQuery.data?.total}
              onPage={setTxPage}
              onRetry={() => void txQuery.refetch()}
            >
                <PageTable
                  alignTop
                  headers={["Timestamp", "ID", "Received", "Spent", "Amount", "Status"]}
                  className="w-full md:text-sm lg:text-base"
                  additionalClassNames={{ 2: "hidden md:table-cell", 3: "hidden md:table-cell" }}
                  rows={transactions.map((transaction) => [
                    <Tooltip
                      message={dayjs(transaction.blockTime).format("MMM D, YYYY h:mm A")}
                      display={TooltipDisplayMode.Hover}
                    >
                      {dayjs(transaction.blockTime).fromNow()}
                    </Tooltip>,
                    <KasLink shorten linkType="transaction" link to={transaction.transactionId} mono />,
                    <span className="text-nowrap">
                      {formatSompi(parseSompi(transaction.received), { group: true, minDecimals: 2 })}
                    </span>,
                    <span className="text-nowrap">
                      {formatSompi(parseSompi(transaction.spent), { group: true, minDecimals: 2 })}
                    </span>,
                    <Amount
                      sompi={parseSompi(transaction.received) - parseSompi(transaction.spent)}
                      signed
                      testId="tx-amount"
                    />,
                    // the address history holds only selected-chain-accepted transactions
                    <AcceptanceTag accepted />,
                  ])}
                />
            </AddressList>
          </div>
        )}

        {isTabActive("utxos") && (
          <AddressList
            state={utxoState}
            noun="UTXOs"
            page={utxoPage}
            size={UTXO_PAGE_SIZE}
            total={utxoQuery.data?.total}
            onPage={setUtxoPage}
            onRetry={() => void utxoQuery.refetch()}
          >
                <PageTable
                  alignTop
                  rows={utxos.map((utxo) => [
                    utxo.utxoEntry.blockDaaScore,
                    <span className="whitespace-nowrap">
                      <KasLink linkType="transaction" to={utxo.outpoint.transactionId} link shorten mono />
                      {` #${utxo.outpoint.index}`}
                    </span>,
                    <Tags>
                      <OutputTag
                        output={{
                          // UTXO rows carry no address. OutputTag checks the page address against each script.
                          script_public_key_address: pqAddress ? address : null,
                          script_public_key: utxo.utxoEntry.scriptPublicKey?.scriptPublicKey,
                          script_public_key_type: utxo.utxoEntry.scriptType,
                          script_version: utxo.utxoEntry.scriptPublicKey?.version,
                        }}
                      />
                      {utxo.utxoEntry.isCoinbase && <Tag tone="neutral">Mining Reward</Tag>}
                      {utxo.utxoEntry.isCoinbase && (
                        <MaturityTag
                          state={maturity(
                            utxo.utxoEntry.blockDaaScore,
                            ready?.coverage?.node_virtual_daa_score,
                            profile?.coinbaseMaturityDaa,
                          )}
                          maturityDaa={profile?.coinbaseMaturityDaa}
                        />
                      )}
                    </Tags>,
                    <Amount sompi={parseSompi(utxo.utxoEntry.amount ?? "0")} />,
                  ])}
                  headers={["Block DAA score", "Output", "Type and state", "Amount"]}
                />
          </AddressList>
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

const TX_PAGE_SIZE = 10;
const UTXO_PAGE_SIZE = 50;

/** The page shown for this address: another address starts at page 1 in the same render, before any request. */
function useAddressPageNumber(address: string): [number, (page: number) => void] {
  const [shown, setShown] = useState({ address, page: 1 });
  return [shown.address === address ? shown.page : 1, (page) => setShown({ address, page })];
}

/** The rows of one page, or why there are none: a failed request or an incomplete index is never shown as "none". */
function AddressList({
  state,
  noun,
  page,
  size,
  total,
  onPage,
  onRetry,
  children,
}: {
  state: ListState;
  noun: "transactions" | "UTXOs";
  page: number;
  size: number;
  total: number | undefined;
  onPage: (page: number) => void;
  onRetry: () => void;
  children: React.ReactNode;
}) {
  const pages = total === undefined ? undefined : pageCount(total, size);
  // The list became shorter than the page shown (a reorg, or outputs were spent): go back to its last page.
  useEffect(() => {
    if (pages !== undefined && page > pages) onPage(pages);
  });
  const retry = (
    <button type="button" className="cursor-pointer underline" onClick={onRetry}>
      Try again
    </button>
  );
  const showRows = state.kind === "rows" || (state.kind === "failed" && state.rows);

  return (
    <div className="flex w-full flex-col" data-testid={`${noun.toLowerCase()}-list`} data-state={state.kind}>
      {showRows && children}
      {state.kind === "failed" && state.rows && (
        <div className="text-amber-700 dark:text-amber-300">Could not refresh; showing an earlier answer. {retry}</div>
      )}
      {state.kind === "loading" && <LoadingMessage>{`Loading ${noun}...`}</LoadingMessage>}
      {state.kind === "failed" && !state.rows && (
        <IconMessageBox
          icon="error"
          title={state.invalid ? "Invalid address" : `Could not load ${noun}`}
          description={
            state.invalid ? (
              "Unsupported or malformed address for this network."
            ) : (
              <>The request failed, so it is not known whether this address has any. {retry}</>
            )
          }
        />
      )}
      {state.kind === "unverified_empty" && (
        <IconMessageBox icon="data" title={`No ${noun} found so far`} description={`Not verified: ${state.text}`} />
      )}
      {state.kind === "verified_empty" && (
        <IconMessageBox icon="data" title={`No ${noun}`} description={`This address has no ${noun}.`} />
      )}
      {pages !== undefined && pages > 1 && (
        <div className="ms-auto me-5 flex flex-row items-center justify-center">
          <PageSelector
            currentPage={Math.min(page, pages)}
            totalPages={pages}
            onPageChange={(button) => onPage(movePage(page, button, pages))}
          />
        </div>
      )}
      {pages !== undefined && total !== undefined && total > pages * size && (
        <div className="me-auto ms-auto">
          {`Only the first ${numeral(pages * size).format("0,")} of ${numeral(total).format("0,")} can be opened here.`}
        </div>
      )}
    </div>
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
