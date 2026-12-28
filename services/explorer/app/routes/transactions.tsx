import { withSocialMeta } from "../utils/seo";
import KasLink from "../KasLink";
import PageTable from "../PageTable";
import Transaction from "../assets/transaction.svg";
import { AnimatedValue } from "../components/AnimatedValue";
import { useIncomingBlocks } from "../hooks/useIncomingBlocks";
import { useMempoolSize } from "../hooks/useMempoolSize";
import { useTransactionCount, utcDate } from "../hooks/useTransactionCount";
import { useTransactionsCount } from "../hooks/useTransactionsCount";
import Card from "../layout/Card";
import CardContainer from "../layout/CardContainer";
import FooterHelper from "../layout/FooterHelper";
import MainBox from "../layout/MainBox";
import { formatOutputTotal } from "../utils/sompi";
import numeral from "numeral";

export function meta() {
  return withSocialMeta([
    { title: "Qaspa Transactions List | Qaspa Explorer" },
    {
      name: "description",
      content:
        "Track the latest Qaspa transactions. View transaction ID, sender, recipient, fees, and block confirmations.",
    },
    { name: "keywords", content: "Qaspa transactions, blockchain transfers, transaction ID, sender, receiver, fees" },
  ]);
}

export default function Transactions() {
  const { transactions } = useIncomingBlocks();
  const { data: today, isLoading: isLoadingToday } = useTransactionCount();
  const { data: transactionsCountTotal, isLoading: isLoadingTxCountTotal } = useTransactionsCount();
  const { mempoolSize: mempoolSize } = useMempoolSize();

  const totalTxCount = transactionsCountTotal
    ? transactionsCountTotal.regular + transactionsCountTotal.coinbase
    : undefined;


  return (
    <>
      <MainBox>
        <CardContainer title="Transactions">
          <Card title="Accepted transactions" loading={isLoadingTxCountTotal} value={numeral(totalTxCount).format("0,0")} />
          <Card
            title={`Accepted on ${today?.date ?? utcDate()} (UTC)`}
            value={today ? numeral(today.regular + today.coinbase).format("0,0") : "Unavailable"}
            subtext={today && `${numeral(today.regular).format("0,0")} payments, ${numeral(today.coinbase).format("0,0")} mining rewards`}
            loading={isLoadingToday}
          />
          <Card title="Mempool size" value={<AnimatedValue value={String(mempoolSize)} duration={600} />} />
        </CardContainer>
      </MainBox>

      <MainBox>

        <PageTable
          className="text-black w-full"
          headers={["Timestamp", "Transaction ID", "Total outputs (incl. change)"]}
          additionalClassNames={{ 1: "overflow-hidden " }}
          rows={transactions.map((transaction) => [
            "a moment ago",
            <KasLink linkType="transaction" link to={transaction.txId} mono />,
            <OutputTotal sompi={transaction.outputTotalSompi} />,
          ])}
        />
      </MainBox>
      <FooterHelper icon={Transaction}>
        A transaction is a cryptographically signed command that modifies the blockchain's state. Block explorers
        monitor and display the details of every transaction within the network.
      </FooterHelper>
    </>
  );
}

const OutputTotal = ({ sompi }: { sompi: string | null | undefined }) => {
  const total = formatOutputTotal(sompi);
  if (total === null) return <span className="text-gray-500 dark:text-gray-400">Unknown</span>;
  return (
    <>
      {total}
      <span className="text-gray-500 dark:text-gray-400 text-nowrap"> QASPA</span>
    </>
  );
};
