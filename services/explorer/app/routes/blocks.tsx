import KasLink from "../KasLink";
import PageTable from "../PageTable";
import Box from "../assets/box.svg";
import { AnimatedValue } from "../components/AnimatedValue";
import { useBlockdagInfo } from "../hooks/useBlockDagInfo";
import { useBlocks } from "../hooks/useBlocks";
import { useIncomingBlocks } from "../hooks/useIncomingBlocks";
import { useTransactionsCount } from "../hooks/useTransactionsCount";
import Card from "../layout/Card";
import CardContainer from "../layout/CardContainer";
import FooterHelper from "../layout/FooterHelper";
import MainBox from "../layout/MainBox";
import dayjs from "dayjs";
import localeData from "dayjs/plugin/localeData";
import localizedFormat from "dayjs/plugin/localizedFormat";
import relativeTime from "dayjs/plugin/relativeTime";
import numeral from "numeral";
import { useMemo } from "react";

dayjs().locale("en");
dayjs.extend(relativeTime);
dayjs.extend(localeData);
dayjs.extend(localizedFormat);

export function meta() {
  return [
    { title: "Blocks | Qaspa Explorer" },
    { name: "description", content: "Recent Qaspa blocks." },
  ];
}

export default function Blocks() {
  const { data: blockDagInfo, isLoading: isLoadingBlockDagInfo } = useBlockdagInfo();
  const { data: transactionsCount, isLoading: isLoadingTxCount } = useTransactionsCount();
  const { data: blocks = [], isError: isBlocksError } = useBlocks(20);
  const { blocksPerSecond, newBlockHashes, blocks: liveBlocks } = useIncomingBlocks();

  // Merge live blocks with initial blocks, preferring live data
  const displayBlocks = useMemo(() => {
    if (liveBlocks.length > 0) {
      // Use live blocks when available
      return liveBlocks.slice(0, 10).map((b) => ({
        hash: b.block_hash,
        blueScore: b.blueScore,
        timestamp: b.timestamp,
        txCount: b.txCount,
      }));
    }
    // Fallback to initial blocks from API
    return blocks.slice(0, 10);
  }, [liveBlocks, blocks]);

  // Generate row class names for new blocks
  const rowClassNames = useMemo(() => {
    return displayBlocks.map((block) =>
      newBlockHashes.has(block.hash) ? "block-new" : ""
    );
  }, [displayBlocks, newBlockHashes]);

  const totalTxCount = transactionsCount ? (transactionsCount.regular ?? 0) + (transactionsCount.coinbase ?? 0) : undefined;
  // observed from live block events while the page is open; nothing is assumed before the first one
  const bpsDisplay = blocksPerSecond > 0 ? `${numeral(blocksPerSecond).format("0.0")} bps` : "Not observed yet";

  return (
    <>
      <MainBox>
        <CardContainer title="Blocks">
          <Card
            loading={isLoadingBlockDagInfo}
            title="Indexed blocks"
            value={
              <AnimatedValue
                value={blockDagInfo ? BigInt(blockDagInfo.blockCount).toLocaleString("en-US") : "Unavailable"}
                duration={1200}
              />
            }
          />
          <Card loading={isLoadingTxCount} title="Accepted transactions" value={numeral(totalTxCount).format("0,0")} />
          <Card
            title="Blocks per second"
            value={
              <AnimatedValue
                value={bpsDisplay}
                duration={800}
              />
            }
          />
        </CardContainer>
      </MainBox>

      <div className="flex w-full flex-col rounded-4xl bg-white dark:bg-slate-800 p-4 text-left sm:p-8">

        <PageTable
          className="text-black"
          headers={["Timestamp", "Hash", "BlueScore", "TX Count"]}
          additionalClassNames={{ 1: "overflow-hidden " }}
          rowKeys={displayBlocks.map((block) => block.hash)}
          rowClassNames={rowClassNames}
          rows={displayBlocks.map((block) => [
            dayjs(Number(block.timestamp)).format("HH:mm:ss"),
            <KasLink key={block.hash} linkType="block" link to={block.hash} mono />,
            block.blueScore,
            block.txCount,
          ])}
        />
      </div>
      <FooterHelper icon={Box}>
        <span>
          A block is a secure, sequential record in the blockchain containing verified transactions, a unique hash, and
          a reference to the previous block, ensuring data integrity.
        </span>
      </FooterHelper>
    </>
  );
}
