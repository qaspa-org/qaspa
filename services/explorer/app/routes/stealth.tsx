import { withSocialMeta } from "../utils/seo";
import { STAGE_A_PRIVACY } from "../utils/qaspa";
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Link } from "react-router";

import ErrorMessage from "../ErrorMessage";
import LoadingMessage from "../LoadingMessage";
import { getStealthOutputs, type ListOutputsResult } from "../api/qaspa-api-client";
import { StealthOutputCard } from "../components/stealth";
import FooterHelper from "../layout/FooterHelper";
import type { Route } from "./+types/stealth";

export function meta() {
  return withSocialMeta([
    { title: "Stealth Outputs | Qaspa Explorer" },
    {
      name: "description",
      content: "Browse all stealth outputs on the Qaspa network. Privacy-preserving payments with view tags.",
    },
    { name: "keywords", content: "Qaspa, stealth, privacy, view tag, outputs, blockchain" },
  ]);
}

/** Stage A only: a direct link answers 404 in the Stage B profile. */
export function loader() {
  if (!STAGE_A_PRIVACY) throw new Response("Not Found", { status: 404 });
  return null;
}

export default function StealthOutputsRoute() {
  const [unspentOnly, setUnspentOnly] = useState(false);
  const [anchorFilter, setAnchorFilter] = useState("");
  const [anchorInput, setAnchorInput] = useState("");
  const [cursor, setCursor] = useState<string | undefined>(undefined);
  const [allOutputs, setAllOutputs] = useState<ListOutputsResult["outputs"]>([]);

  const { data, isLoading, error, refetch } = useQuery({
    queryKey: ["stealth-outputs", unspentOnly, anchorFilter, cursor],
    queryFn: () => getStealthOutputs(50, cursor, unspentOnly, anchorFilter || undefined),
  });

  // Handle filter change - reset everything
  const handleFilterChange = (checked: boolean) => {
    setUnspentOnly(checked);
    setCursor(undefined);
    setAllOutputs([]);
  };

  // Handle anchor filter
  const handleAnchorSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    setAnchorFilter(anchorInput.trim());
    setCursor(undefined);
    setAllOutputs([]);
  };

  const clearAnchorFilter = () => {
    setAnchorFilter("");
    setAnchorInput("");
    setCursor(undefined);
    setAllOutputs([]);
  };

  // Merge new data with existing
  const displayOutputs = cursor
    ? [...allOutputs, ...(data?.outputs || [])]
    : data?.outputs || [];

  const handleLoadMore = () => {
    if (!data?.next_cursor) return;
    setAllOutputs(displayOutputs);
    setCursor(data.next_cursor);
  };

  if (isLoading && !cursor) {
    return <LoadingMessage>Loading stealth outputs</LoadingMessage>;
  }

  if (error) {
    return (
      <ErrorMessage>
        Failed to load stealth outputs
      </ErrorMessage>
    );
  }

  return (
    <div className="w-full flex flex-col pt-4">
      <div className="flex flex-col bg-white dark:bg-slate-800 p-4 rounded-xl shadow-md">
        <div className="flex items-center justify-between mb-4">
          <div className="flex items-center gap-3">
            <h1 className="text-2xl font-bold">Stealth Outputs</h1>
            <span className="px-3 py-1 rounded-full text-sm bg-purple-100 dark:bg-purple-900/50 text-purple-700 dark:text-purple-300">
              {displayOutputs.length} loaded
            </span>
          </div>
          <Link
            to="/stealth/scan"
            className="px-4 py-2 bg-purple-600 text-white rounded-lg hover:bg-purple-700 transition-colors text-sm font-medium"
          >
            Scan by View Tag
          </Link>
        </div>

        <div className="mb-4 p-3 bg-gray-50 dark:bg-slate-700 rounded-lg space-y-3">
          <div className="flex items-center gap-4">
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={unspentOnly}
                onChange={(e) => handleFilterChange(e.target.checked)}
                className="w-4 h-4 text-purple-600 rounded focus:ring-purple-500"
              />
              <span className="text-sm text-gray-700 dark:text-gray-300">Show only unspent outputs</span>
            </label>
          </div>

          <form onSubmit={handleAnchorSubmit} className="flex items-center gap-2">
            <label className="text-sm text-gray-700 dark:text-gray-300 whitespace-nowrap">Anchor:</label>
            <input
              type="text"
              value={anchorInput}
              onChange={(e) => setAnchorInput(e.target.value)}
              placeholder="Enter anchor ID to filter..."
              className="flex-1 px-3 py-1.5 text-sm border border-gray-300 dark:border-slate-600 dark:bg-slate-600 dark:text-gray-100 rounded-lg focus:ring-2 focus:ring-purple-500 focus:border-purple-500"
            />
            <button
              type="submit"
              disabled={!anchorInput.trim()}
              className="px-3 py-1.5 text-sm bg-purple-600 text-white rounded-lg hover:bg-purple-700 transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
            >
              Filter
            </button>
            {anchorFilter && (
              <button
                type="button"
                onClick={clearAnchorFilter}
                className="px-3 py-1.5 text-sm bg-gray-200 dark:bg-slate-600 text-gray-700 dark:text-gray-300 rounded-lg hover:bg-gray-300 dark:hover:bg-slate-500 transition-colors"
              >
                Clear
              </button>
            )}
          </form>

          {anchorFilter && (
            <div className="flex items-center gap-2 text-sm">
              <span className="text-gray-600 dark:text-gray-400">Filtering by anchor:</span>
              <code className="px-2 py-0.5 bg-purple-100 dark:bg-purple-900/50 text-purple-700 dark:text-purple-300 rounded font-mono text-xs">
                {anchorFilter.length > 20 ? `${anchorFilter.slice(0, 10)}...${anchorFilter.slice(-10)}` : anchorFilter}
              </code>
            </div>
          )}
        </div>

        {!displayOutputs.length ? (
          <div className="text-center py-8 text-gray-500 dark:text-gray-400">
            <p className="text-lg mb-2">No stealth outputs found</p>
            <p className="text-sm">
              {anchorFilter
                ? `No outputs found for anchor "${anchorFilter.slice(0, 16)}..."`
                : unspentOnly
                  ? "There are no unspent stealth outputs at this time."
                  : "There are no stealth outputs on the network yet."}
            </p>
          </div>
        ) : (
          <>
            <div className="space-y-3">
              {displayOutputs.map((output) => (
                <StealthOutputCard
                  key={`${output.transaction_id}-${output.output_index}`}
                  output={output}
                  showBlockInfo={true}
                  showTxLink={true}
                />
              ))}
            </div>

            {data?.next_cursor && (
              <div className="mt-4 flex justify-center">
                <button
                  onClick={handleLoadMore}
                  disabled={isLoading}
                  className="px-6 py-2 bg-purple-600 text-white rounded-lg hover:bg-purple-700 transition-colors disabled:opacity-50"
                >
                  {isLoading && cursor ? "Loading..." : "Load More"}
                </button>
              </div>
            )}
          </>
        )}
      </div>

      <div className="mt-6 p-4 bg-purple-50 dark:bg-purple-900/20 rounded-lg border border-purple-200 dark:border-purple-800">
        <h3 className="font-semibold text-purple-800 dark:text-purple-300 mb-2">About Stealth Outputs</h3>
        <p className="text-sm text-purple-700 dark:text-purple-400">
          Stealth outputs provide receiver privacy by generating one-time addresses
          for each payment. Only the recipient with the corresponding scan key can
          identify their incoming transactions. Use the "Scan by View Tag" feature
          to efficiently find outputs matching your view tag.
        </p>
      </div>

      <FooterHelper>
        Browse all stealth outputs on the network. Use filters to find specific outputs
        or scan by view tag to find your own payments.
      </FooterHelper>
    </div>
  );
}
