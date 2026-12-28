import { withSocialMeta } from "../utils/seo";
import KasLink from "../KasLink";
import PageTable from "../PageTable";
import Box from "../assets/box.svg";
import { useQuery } from "@tanstack/react-query";
import Card from "../layout/Card";
import CardContainer from "../layout/CardContainer";
import FooterHelper from "../layout/FooterHelper";
import HelperBox from "../layout/HelperBox";
import MainBox from "../layout/MainBox";
import dayjs from "dayjs";
import relativeTime from "dayjs/plugin/relativeTime";
import numeral from "numeral";
import { useState } from "react";
import { getMempoolTransactions, type MempoolTransaction } from "../api/qaspa-api-client";
import { useFeeEstimate } from "../hooks/useFeeEstimate";
import { SOMPI_PER_KAS, formatSompi, parseSompi } from "../utils/sompi";

dayjs.extend(relativeTime);

export function meta() {
  return withSocialMeta([
    { title: "Mempool | Qaspa Explorer" },
    {
      name: "description",
      content: "View pending transactions in the Qaspa mempool. Monitor fee rates, transaction sizes, and estimated confirmation times.",
    },
    { name: "keywords", content: "Qaspa mempool, pending transactions, fee rates, confirmation time" },
  ]);
}

type SortField = "fee_rate" | "fee" | "amount";
type SortOrder = "asc" | "desc";

export default function Mempool() {
  const [sortBy, setSortBy] = useState<SortField>("fee_rate");
  const [order, setOrder] = useState<SortOrder>("desc");
  const [limit] = useState(50);

  const { data: mempoolData, isLoading: isLoadingMempool, isError: isMempoolError } = useQuery({
    queryKey: ["mempool", limit, sortBy, order],
    queryFn: () => getMempoolTransactions(limit, sortBy, order),
    refetchInterval: 5000,
  });

  const { data: feeEstimate, isLoading: isLoadingFee } = useFeeEstimate();

  const handleSort = (field: SortField) => {
    if (sortBy === field) {
      setOrder(order === "desc" ? "asc" : "desc");
    } else {
      setSortBy(field);
      setOrder("desc");
    }
  };

  const formatFeeRate = (rate: number) => {
    return numeral(rate).format("0.00");
  };

  const formatAmount = (sompiString: string) => {
    const sompi = parseSompi(sompiString);
    if (sompi >= 1000n * SOMPI_PER_KAS) {
      return formatSompi(sompi, { group: true, maxDecimals: 0 }) + " QASPA";
    }
    return formatSompi(sompi, { minDecimals: 2, maxDecimals: 2 }) + " QASPA";
  };

  return (
    <>
      <MainBox>
        <CardContainer title="Mempool">
          <Card
            loading={isLoadingMempool}
            title="Pending Transactions"
            value={mempoolData ? numeral(mempoolData.size).format("0,0") : "0"}
          />
          <Card
            loading={isLoadingMempool}
            title="Total Fees"
            value={mempoolData ? formatAmount(mempoolData.total_fees) : "0 QASPA"}
          />
          <Card
            loading={isLoadingFee}
            title="Low Priority Fee"
            value={feeEstimate ? `${formatFeeRate(feeEstimate.priority_bucket.low)} sompi/g` : "Unavailable"}
          />
          <Card
            loading={isLoadingFee}
            title="High Priority Fee"
            value={feeEstimate ? `${formatFeeRate(feeEstimate.priority_bucket.high)} sompi/g` : "Unavailable"}
          />
        </CardContainer>
      </MainBox>

      <div className="flex w-full flex-col rounded-4xl bg-white p-4 text-left sm:p-8">
        <HelperBox>
          The mempool contains{" "}
          <span className="font-medium">{mempoolData?.size ?? 0}</span> pending transactions.
          {feeEstimate && (
            <>
              {" "}Recommended fee rate for fast confirmation:{" "}
              <span className="font-medium">{formatFeeRate(feeEstimate.priority_bucket.high)} sompi/gram</span>.
            </>
          )}
        </HelperBox>

        {isMempoolError ? (
          <div className="py-8 text-center text-gray-500">
            Mempool data is not available. The node connection may be unavailable.
          </div>
        ) : (
          <>
            <div className="mb-4 flex gap-2">
              <SortButton
                active={sortBy === "fee_rate"}
                order={sortBy === "fee_rate" ? order : undefined}
                onClick={() => handleSort("fee_rate")}
              >
                Fee Rate
              </SortButton>
              <SortButton
                active={sortBy === "fee"}
                order={sortBy === "fee" ? order : undefined}
                onClick={() => handleSort("fee")}
              >
                Fee
              </SortButton>
              <SortButton
                active={sortBy === "amount"}
                order={sortBy === "amount" ? order : undefined}
                onClick={() => handleSort("amount")}
              >
                Amount
              </SortButton>
            </div>

            <PageTable
              className="text-black"
              headers={["Transaction ID", "Fee Rate", "Fee", "Amount", "Inputs", "Outputs"]}
              additionalClassNames={{ 0: "overflow-hidden" }}
              rowKeys={(mempoolData?.transactions ?? []).map((tx: MempoolTransaction) => tx.transaction_id)}
              rows={(mempoolData?.transactions ?? []).map((tx: MempoolTransaction) => [
                <KasLink key={tx.transaction_id} linkType="transaction" link to={tx.transaction_id} mono />,
                `${formatFeeRate(tx.fee_rate)} sompi/g`,
                `${parseSompi(tx.fee)} sompi`,
                formatAmount(tx.total_amount),
                tx.inputs_count,
                tx.outputs_count,
              ])}
            />

            {mempoolData?.transactions.length === 0 && (
              <div className="py-8 text-center text-gray-500">
                No pending transactions in the mempool.
              </div>
            )}
          </>
        )}
      </div>

      <FooterHelper icon={Box}>
        <span>
          The mempool is a waiting area for transactions that have been broadcast but not yet confirmed.
          Transactions with higher fee rates are typically confirmed faster.
        </span>
      </FooterHelper>
    </>
  );
}

interface SortButtonProps {
  active: boolean;
  order?: SortOrder;
  onClick: () => void;
  children: React.ReactNode;
}

function SortButton({ active, order, onClick, children }: SortButtonProps) {
  return (
    <button
      onClick={onClick}
      className={`rounded-lg px-3 py-1 text-sm transition-colors ${
        active
          ? "bg-primary-500 text-white"
          : "bg-gray-100 text-gray-700 hover:bg-gray-200"
      }`}
    >
      {children}
      {active && order && (
        <span className="ml-1">{order === "desc" ? "↓" : "↑"}</span>
      )}
    </button>
  );
}
