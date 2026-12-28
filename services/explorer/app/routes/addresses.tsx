import { withSocialMeta } from "../utils/seo";
import KasLink from "../KasLink";
import LoadingMessage from "../LoadingMessage";
import PageTable from "../PageTable";
import AccountBalanceWallet from "../assets/account_balance_wallet.svg";
import { useAddressDistribution } from "../hooks/useAddressDistribution";
import { useAddressNames } from "../hooks/useAddressNames";
import { useCoinSupply } from "../hooks/useCoinSupply";
import { useTopAddresses } from "../hooks/useTopAddresses";
import Card from "../layout/Card";
import CardContainer from "../layout/CardContainer";
import FooterHelper from "../layout/FooterHelper";
import MainBox from "../layout/MainBox";
import { formatSompi, parseSompi, sompiToApproxKas } from "../utils/sompi";
import numeral from "numeral";

export function meta() {
  return withSocialMeta([
    { title: "Qaspa Addresses List | Qaspa Explorer" },
    {
      name: "description",
      content: "Browse Qaspa addresses. Track balances, transaction history, and recent activity on the network.",
    },
    { name: "keywords", content: "Qaspa addresses, blockchain explorer, wallet, transaction history, balances" },
  ]);
}

export default function Addresses() {
  const { data: topAddresses, isLoading, isError } = useTopAddresses();
  const { data: coinSupply, isLoading: isLoadingSupply } = useCoinSupply();

  const { data: addressNames } = useAddressNames();
  const { data: addressDistribution, isLoading: isLoadingDistribution } = useAddressDistribution();

  if (isLoading || isLoadingSupply) {
    return <LoadingMessage>Loading addresses</LoadingMessage>;
  }

  if (isError || !topAddresses?.ranking) {
    return <LoadingMessage>Unable to load addresses data</LoadingMessage>;
  }

  const getAddressCountAbove1KAS = () => {
    if (!addressDistribution || !addressDistribution[0]) return 0;
    return addressDistribution[0].tiers?.reduce((acc, curr) => acc + (curr.tier > 0 ? curr.count : 0), 0) ?? 0;
  };

  const calculateSum = (top: number) =>
    topAddresses.ranking.slice(0, top).reduce((acc, curr) => acc + sompiToApproxKas(parseSompi(curr.amount)), 0);

  // Get circulating supply in KAS for percentage calculations
  // circulatingSupply from API is in KAS units (already divided by sompiPerKAS)
  const circSupplyKAS =
    coinSupply?.circulatingSupply && coinSupply.circulatingSupply > 0 ? coinSupply.circulatingSupply : null;

  const formatPercentage = (amountKAS: number) => {
    if (!circSupplyKAS) return "—";
    return numeral((amountKAS / circSupplyKAS) * 100).format("0.00");
  };

  return (
    <>
      <MainBox>
        <CardContainer title="Addresses">
          <Card
            title="Number of addresses"
            loading={isLoadingDistribution}
            value={`${numeral(getAddressCountAbove1KAS()).format("0,")}`}
            subtext="with at least 1 QASPA"
          />
          <Card
            title="Top 10 addresses"
            loading={isLoadingSupply}
            value={`${formatPercentage(calculateSum(10))}%`}
            subtext="of circulating supply"
          />
          <Card
            title="Top 100 addresses"
            loading={isLoadingSupply}
            value={`${formatPercentage(calculateSum(100))}%`}
            subtext="of circulating supply"
          />
          <Card
            title="Top 1000 addresses"
            loading={isLoadingSupply}
            value={`${formatPercentage(calculateSum(1000))}%`}
            subtext="of circulating supply"
          />
        </CardContainer>
      </MainBox>

      <div className="flex w-full flex-col rounded-4xl bg-white p-4 text-left text-gray-500 sm:p-8">
        <PageTable
          className="text-black"
          headers={["Rank", "Address", "Label", "Balance", "Percentage"]}
          rowKeys={topAddresses.ranking.slice(0, 100).map((addressInfo) => addressInfo.address)}
          rows={topAddresses.ranking.slice(0, 100).map((addressInfo) => [
            addressInfo.rank + 1,
            <KasLink linkType="address" link to={addressInfo.address} mono />,
            addressNames && addressNames[addressInfo.address] && (
              <div className="inline-block bg-accent-yellow text-alert rounded-full px-2 text-center text-nowrap min-h-5">
                {addressNames[addressInfo.address]}
              </div>
            ),
            <span className="text-nowrap">
              {formatSompi(parseSompi(addressInfo.amount), { group: true, minDecimals: 2 })}
              <span className="text-gray-500 text-nowrap"> QASPA</span>
            </span>,
            <>
              {formatPercentage(sompiToApproxKas(parseSompi(addressInfo.amount)))}
              <span className="text-gray-500">&nbsp;%</span>
            </>,
          ])}
        />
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
