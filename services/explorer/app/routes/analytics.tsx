import { useQuery } from "@tanstack/react-query";
import { useCallback } from "react";
import { Link } from "react-router";
import {
  PieChart,
  Pie,
  Cell,
  ResponsiveContainer,
  Legend,
  Tooltip,
} from "recharts";

import ErrorMessage from "../ErrorMessage";
import LoadingMessage from "../LoadingMessage";
import { getStealthStats, getMempoolSize, getFeeEstimate, type StealthStats } from "../api/qaspa-api-client";
import { AreaChartComponent } from "../components/charts/AreaChartComponent";
import { LineChartComponent } from "../components/charts/LineChartComponent";
import { TransactionVolumeChart } from "../components/charts/TransactionVolumeChart";
import { useAnalyticsHistory, useFeeHistory } from "../hooks/useAnalyticsHistory";
import { useCoinSupply } from "../hooks/useCoinSupply";
import { useHashrate } from "../hooks/useHashrate";
import { SOMPI_PER_KAS, formatSompi, parseSompi, sompiToApproxKas } from "../utils/sompi";

export function meta() {
  return [
    { title: "Analytics - Network Stats | Qaspa Explorer" },
    {
      name: "description",
      content:
        "Analyze the Qaspa blockchain with real-time charts and statistics. Track stealth outputs, privacy metrics, and network growth.",
    },
    {
      name: "keywords",
      content: "Qaspa analytics, blockchain stats, stealth outputs, privacy metrics",
    },
  ];
}

// value / divisor rounded to 2 decimals, using exact BigInt arithmetic
function fixed2(value: bigint, divisor: bigint): string {
  const scaled = (value * 100n + divisor / 2n) / divisor;
  return `${scaled / 100n}.${(scaled % 100n).toString().padStart(2, "0")}`;
}

function formatAmount(sompiString: string): string {
  const sompi = parseSompi(sompiString);
  if (sompi >= 1_000_000n * SOMPI_PER_KAS) {
    return `${fixed2(sompi, 1_000_000n * SOMPI_PER_KAS)}M`;
  }
  if (sompi >= 1_000n * SOMPI_PER_KAS) {
    return `${fixed2(sompi, 1_000n * SOMPI_PER_KAS)}K`;
  }
  return formatSompi(sompi, { minDecimals: 2, maxDecimals: 2 });
}

function StatCard({
  title,
  value,
  subtitle,
  color = "purple",
}: {
  title: string;
  value: string | number;
  subtitle?: string;
  color?: "purple" | "green" | "blue" | "orange";
}) {
  const colorClasses = {
    purple: "from-purple-500 to-purple-600",
    green: "from-green-500 to-green-600",
    blue: "from-blue-500 to-blue-600",
    orange: "from-orange-500 to-orange-600",
  };

  return (
    <div className="bg-white dark:bg-slate-800 rounded-xl shadow-md p-6">
      <div className="text-sm text-gray-500 dark:text-gray-400 mb-1">{title}</div>
      <div
        className={`text-3xl font-bold bg-gradient-to-r ${colorClasses[color]} bg-clip-text text-transparent`}
      >
        {value}
      </div>
      {subtitle && <div className="text-xs text-gray-400 dark:text-gray-500 mt-1">{subtitle}</div>}
    </div>
  );
}

function NetworkStatsSection({
  hashrate,
  circulatingSupply,
  maxSupply,
}: {
  hashrate?: { hashrate_formatted?: string; difficulty?: number };
  circulatingSupply?: number;
  maxSupply?: number;
}) {
  const minedPercent = circulatingSupply && maxSupply
    ? ((circulatingSupply / maxSupply) * 100).toFixed(2)
    : "0";

  const supplyData = [
    { name: "Mined", value: circulatingSupply || 0 },
    { name: "Remaining", value: (maxSupply || 0) - (circulatingSupply || 0) },
  ];

  const supplyColors = [COLORS.purple, "#e5e7eb"];

  return (
    <div className="bg-white dark:bg-slate-800 rounded-xl shadow-md p-6 mb-6">
      <h2 className="text-xl font-bold mb-6 dark:text-gray-100">Network Statistics</h2>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4 mb-6">
        <StatCard
          title="Network Hashrate"
          value={hashrate?.hashrate_formatted || "N/A"}
          color="blue"
        />
        <StatCard
          title="Network Difficulty"
          value={hashrate?.difficulty?.toExponential(2) || "N/A"}
          color="purple"
        />
        <StatCard
          title="Supply Mined"
          value={`${minedPercent}%`}
          subtitle={`${((circulatingSupply || 0) / 1_000_000_000).toFixed(2)}B / ${((maxSupply || 0) / 1_000_000_000).toFixed(0)}B QAS`}
          color="green"
        />
      </div>

      {maxSupply && maxSupply > 0 && (
        <div className="bg-gray-50 dark:bg-slate-700 rounded-lg p-4">
          <div className="text-sm font-medium text-gray-700 dark:text-gray-300 mb-3">Supply Distribution</div>
          <ResponsiveContainer width="100%" height={200}>
            <PieChart>
              <Pie
                data={supplyData}
                cx="50%"
                cy="50%"
                innerRadius={50}
                outerRadius={80}
                paddingAngle={2}
                dataKey="value"
              >
                {supplyData.map((entry, index) => (
                  <Cell key={`cell-${index}`} fill={supplyColors[index]} />
                ))}
              </Pie>
              <Tooltip
                formatter={(value) => typeof value === "number" ? `${(value / 1_000_000_000).toFixed(2)}B QAS` : "N/A"}
                contentStyle={{
                  backgroundColor: "white",
                  border: "1px solid #e5e7eb",
                  borderRadius: "8px",
                }}
              />
              <Legend />
            </PieChart>
          </ResponsiveContainer>
        </div>
      )}
    </div>
  );
}

const COLORS = {
  spent: "#ef4444",
  unspent: "#22c55e",
  purple: "#a855f7",
  blue: "#3b82f6",
};

function StealthPieChart({ stats }: { stats: StealthStats }) {
  const spentOutputs = Math.max(0, stats.total_outputs - stats.total_unspent);

  const pieData = [
    { name: "Spent", value: spentOutputs, color: COLORS.spent },
    { name: "Unspent", value: stats.total_unspent, color: COLORS.unspent },
  ];

  if (stats.total_outputs === 0) {
    return (
      <div className="h-64 flex items-center justify-center text-gray-500">
        No data available
      </div>
    );
  }

  return (
    <ResponsiveContainer width="100%" height={280}>
      <PieChart>
        <Pie
          data={pieData}
          cx="50%"
          cy="50%"
          innerRadius={60}
          outerRadius={100}
          paddingAngle={2}
          dataKey="value"
          label={({ name, percent }) => `${name} ${percent === undefined ? "N/A" : `${(percent * 100).toFixed(1)}%`}`}
        >
          {pieData.map((entry, index) => (
            <Cell key={`cell-${index}`} fill={entry.color} />
          ))}
        </Pie>
        <Tooltip
          formatter={(value) => typeof value === "number" ? value.toLocaleString() : "N/A"}
          contentStyle={{
            backgroundColor: "white",
            border: "1px solid #e5e7eb",
            borderRadius: "8px",
          }}
        />
        <Legend />
      </PieChart>
    </ResponsiveContainer>
  );
}

function VolumeChart({ stats }: { stats: StealthStats }) {
  const totalAmount = parseSompi(stats.total_amount_sompi);
  const unspentAmount = parseSompi(stats.unspent_amount_sompi);
  const spentAmount = totalAmount > unspentAmount ? totalAmount - unspentAmount : 0n;

  // Chart geometry is floating point by nature; amounts themselves stay BigInt.
  const volumeData = [
    { name: "Spent", value: sompiToApproxKas(spentAmount), color: COLORS.spent },
    { name: "Unspent", value: sompiToApproxKas(unspentAmount), color: COLORS.unspent },
  ];

  if (totalAmount === 0n) {
    return (
      <div className="h-64 flex items-center justify-center text-gray-500">
        No data available
      </div>
    );
  }

  return (
    <ResponsiveContainer width="100%" height={280}>
      <PieChart>
        <Pie
          data={volumeData}
          cx="50%"
          cy="50%"
          innerRadius={60}
          outerRadius={100}
          paddingAngle={2}
          dataKey="value"
          label={({ name, percent }) => `${name} ${percent === undefined ? "N/A" : `${(percent * 100).toFixed(1)}%`}`}
        >
          {volumeData.map((entry, index) => (
            <Cell key={`cell-${index}`} fill={entry.color} />
          ))}
        </Pie>
        <Tooltip
          formatter={(value) => typeof value === "number" ? `${value.toLocaleString()} QAS` : "N/A"}
          contentStyle={{
            backgroundColor: "white",
            border: "1px solid #e5e7eb",
            borderRadius: "8px",
          }}
        />
        <Legend />
      </PieChart>
    </ResponsiveContainer>
  );
}

function StealthStatsSection({ stats }: { stats: StealthStats }) {
  const spentOutputs = Math.max(0, stats.total_outputs - stats.total_unspent);
  const spentPercentage =
    stats.total_outputs > 0 ? ((spentOutputs / stats.total_outputs) * 100).toFixed(1) : "0";
  const unspentPercentage =
    stats.total_outputs > 0 ? ((stats.total_unspent / stats.total_outputs) * 100).toFixed(1) : "0";

  return (
    <div className="bg-white dark:bg-slate-800 rounded-xl shadow-md p-6 mb-6">
      <div className="flex items-center justify-between mb-6">
        <div className="flex items-center gap-3">
          <h2 className="text-xl font-bold dark:text-gray-100">Stealth Analytics</h2>
          <span className="px-2 py-0.5 rounded text-xs font-bold text-white bg-gradient-to-r from-purple-600 to-purple-500">
            PRIVACY
          </span>
        </div>
        <Link
          to="/stealth"
          className="text-sm text-purple-600 hover:text-purple-700 hover:underline dark:text-purple-400 dark:hover:text-purple-300"
        >
          View all outputs →
        </Link>
      </div>

      <div className="grid grid-cols-2 md:grid-cols-4 gap-4 mb-6">
        <StatCard title="Total Outputs" value={stats.total_outputs.toLocaleString()} color="purple" />
        <StatCard
          title="Unspent Outputs"
          value={stats.total_unspent.toLocaleString()}
          subtitle={`${unspentPercentage}% of total`}
          color="green"
        />
        <StatCard
          title="Total Volume"
          value={`${formatAmount(stats.total_amount_sompi)} QAS`}
          color="blue"
        />
        <StatCard
          title="Unspent Amount"
          value={`${formatAmount(stats.unspent_amount_sompi)} QAS`}
          subtitle={`${unspentPercentage}% of volume`}
          color="orange"
        />
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-6 mb-6">
        <div className="bg-gray-50 dark:bg-slate-700 rounded-lg p-4">
          <div className="text-sm font-medium text-gray-700 dark:text-gray-300 mb-3">Output Distribution</div>
          <StealthPieChart stats={stats} />
        </div>
        <div className="bg-gray-50 dark:bg-slate-700 rounded-lg p-4">
          <div className="text-sm font-medium text-gray-700 dark:text-gray-300 mb-3">Volume Distribution (QAS)</div>
          <VolumeChart stats={stats} />
        </div>
      </div>

      {stats.total_outputs > 0 && (
        <div className="bg-gray-50 dark:bg-slate-700 rounded-lg p-4">
          <div className="text-sm text-gray-600 dark:text-gray-400 mb-2">Spent vs Unspent Distribution</div>
          <div className="flex h-4 rounded-full overflow-hidden bg-gray-200 dark:bg-slate-600">
            <div
              className="bg-gradient-to-r from-red-400 to-red-500 transition-all duration-500"
              style={{ width: `${spentPercentage}%` }}
              title={`Spent: ${spentOutputs.toLocaleString()} (${spentPercentage}%)`}
            />
            <div
              className="bg-gradient-to-r from-green-400 to-green-500 transition-all duration-500"
              style={{ width: `${unspentPercentage}%` }}
              title={`Unspent: ${stats.total_unspent.toLocaleString()} (${unspentPercentage}%)`}
            />
          </div>
          <div className="flex justify-between mt-2 text-xs text-gray-500 dark:text-gray-400">
            <span className="flex items-center gap-1">
              <span className="w-3 h-3 rounded-full bg-red-400"></span>
              Spent: {spentOutputs.toLocaleString()} ({spentPercentage}%)
            </span>
            <span className="flex items-center gap-1">
              <span className="w-3 h-3 rounded-full bg-green-400"></span>
              Unspent: {stats.total_unspent.toLocaleString()} ({unspentPercentage}%)
            </span>
          </div>
        </div>
      )}
    </div>
  );
}

function HistoricalChartsSection() {
  const mempoolFetcher = useCallback(async () => {
    const result = await getMempoolSize();
    return result.size;
  }, []);

  const feeFetcher = useCallback(async () => {
    const result = await getFeeEstimate();
    return {
      low: result.priority_bucket.low,
      normal: result.priority_bucket.normal,
      high: result.priority_bucket.high,
    };
  }, []);

  const { data: mempoolHistory, latestValue: currentMempoolSize } = useAnalyticsHistory(
    "analytics-mempool-history",
    mempoolFetcher,
    30_000
  );

  const { data: feeHistory } = useFeeHistory(
    "analytics-fee-history",
    feeFetcher,
    30_000
  );

  return (
    <div className="bg-white dark:bg-slate-800 rounded-xl shadow-md p-6 mb-6">
      <div className="flex items-center justify-between mb-6">
        <h2 className="text-xl font-bold dark:text-gray-100">Historical Data</h2>
        <span className="text-xs text-gray-500 dark:text-gray-400">
          Auto-updates every 30s • Stored locally
        </span>
      </div>

      {currentMempoolSize !== null && (
        <div className="mb-4">
          <StatCard
            title="Current Mempool Size"
            value={currentMempoolSize.toLocaleString()}
            subtitle="Pending transactions"
            color="blue"
          />
        </div>
      )}

      <div className="mb-6">
        <TransactionVolumeChart days={30} />
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
        <AreaChartComponent
          data={mempoolHistory}
          title="Mempool Size History"
          color="#3b82f6"
          formatValue={(v) => v.toLocaleString()}
        />
        <LineChartComponent
          data={feeHistory}
          title="Fee Rate History (sompi/gram)"
        />
      </div>

      <div className="mt-4 text-xs text-gray-500 dark:text-gray-400 text-center">
        Transaction volume shows historical data. Mempool and fee charts show data collected during your browsing session.
      </div>
    </div>
  );
}

export default function Analytics() {
  const {
    data: stealthStats,
    isLoading: isLoadingStealth,
    error: stealthError,
  } = useQuery({
    queryKey: ["stealth-stats"],
    queryFn: getStealthStats,
    staleTime: 60_000,
  });

  const { data: coinSupply, isLoading: isLoadingSupply } = useCoinSupply();
  const { data: hashrate, isLoading: isLoadingHashrate } = useHashrate();

  const isLoading = isLoadingStealth || isLoadingSupply || isLoadingHashrate;

  return (
    <div className="w-full flex flex-col pt-4">
      <div className="mb-6">
        <h1 className="text-2xl font-bold mb-2 dark:text-gray-100">Network Analytics</h1>
        <p className="text-gray-600 dark:text-gray-400">
          Real-time statistics and insights about the Qaspa network.
        </p>
      </div>

      {isLoading && <LoadingMessage>Loading analytics</LoadingMessage>}

      {!isLoading && (
        <>
          <NetworkStatsSection
            hashrate={hashrate}
            circulatingSupply={coinSupply?.circulatingSupply}
            maxSupply={coinSupply?.maxSupply}
          />

          <HistoricalChartsSection />

          {stealthError && (
            <ErrorMessage>
              Failed to load stealth statistics
            </ErrorMessage>
          )}

          {stealthStats && <StealthStatsSection stats={stealthStats} />}

          <div className="bg-purple-50 dark:bg-purple-900/30 rounded-lg border border-purple-200 dark:border-purple-800 p-4">
            <h3 className="font-semibold text-purple-800 dark:text-purple-300 mb-2">About Privacy Analytics</h3>
            <p className="text-sm text-purple-700 dark:text-purple-400">
              These statistics provide insights into the usage of Qaspa's privacy features.
              Stealth outputs enable private transactions where only the recipient can identify
              incoming payments using their scan key.
            </p>
          </div>
        </>
      )}
    </div>
  );
}
