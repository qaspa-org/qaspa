import { useState } from "react";
import { Link } from "react-router";

import type { StealthOutput } from "../../api/qaspa-api-client";
import { formatSompi, parseSompi } from "../../utils/sompi";

interface Props {
  output: StealthOutput;
  showBlockInfo?: boolean;
  showTxLink?: boolean;
  compact?: boolean;
}

export function StealthOutputCard({
  output,
  showBlockInfo = false,
  showTxLink = true,
  compact = false,
}: Props) {
  const [expanded, setExpanded] = useState(false);

  const formatAmount = (sompi: string) => {
    return formatSompi(parseSompi(sompi), { group: true, minDecimals: 2 });
  };

  if (compact && !expanded) {
    return (
      <div
        onClick={() => setExpanded(true)}
        className="stealth-output-card rounded-lg border border-purple-500/50 bg-gradient-to-br from-slate-900 to-slate-800 p-3 mb-2 shadow-md cursor-pointer hover:border-purple-400 transition-colors"
      >
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-3">
            <span className="px-2 py-0.5 rounded text-xs font-bold text-white bg-gradient-to-r from-purple-600 to-purple-500">
              VT:{output.view_tag}
            </span>
            <span className="text-green-400 font-bold">
              {formatAmount(output.amount)} QAS
            </span>
            {output.is_coinbase && (
              <span className="px-1.5 py-0.5 rounded text-xs bg-indigo-800 text-white">
                CB
              </span>
            )}
          </div>
          <div className="flex items-center gap-2">
            {output.is_spent ? (
              <span className="text-red-400 text-xs">Spent</span>
            ) : (
              <span className="text-green-400 text-xs">Unspent</span>
            )}
            <svg
              xmlns="http://www.w3.org/2000/svg"
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              strokeWidth="2"
              className="text-gray-400"
            >
              <polyline points="6 9 12 15 18 9" />
            </svg>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className={`stealth-output-card rounded-lg border border-purple-500/50 bg-gradient-to-br from-slate-900 to-slate-800 p-4 mb-3 shadow-lg ${compact ? 'cursor-pointer' : ''}`}>
      <div className="flex items-center gap-3 mb-3">
        <span className="px-2 py-1 rounded text-xs font-bold text-white bg-gradient-to-r from-purple-600 to-purple-500">
          STEALTH
        </span>
        <span className="text-purple-300 font-mono text-sm">
          View Tag: {output.view_tag}
        </span>
        {output.is_coinbase && (
          <span className="px-2 py-0.5 rounded text-xs bg-indigo-800 text-white">
            Coinbase
          </span>
        )}
        {compact && (
          <button
            onClick={() => setExpanded(false)}
            className="ml-auto p-1 hover:bg-gray-700 rounded text-gray-400 hover:text-white"
            title="Collapse"
          >
            <svg
              xmlns="http://www.w3.org/2000/svg"
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              strokeWidth="2"
            >
              <polyline points="18 15 12 9 6 15" />
            </svg>
          </button>
        )}
      </div>

      <div className="space-y-2">
        <div>
          <label className="block text-gray-400 text-xs mb-1">Amount</label>
          <span className="text-green-400 font-bold text-lg">
            {formatAmount(output.amount)} QAS
          </span>
        </div>

        <div>
          <label className="block text-gray-400 text-xs mb-1">
            Ephemeral Pubkey (R)
          </label>
          <div className="flex items-center gap-2">
            <code className="text-purple-300 font-mono text-xs break-all">
              {output.ephemeral_pubkey}
            </code>
            <CopyButton value={output.ephemeral_pubkey} />
          </div>
        </div>

        <div>
          <label className="block text-gray-400 text-xs mb-1">
            Destination Pubkey (P)
          </label>
          <div className="flex items-center gap-2">
            <code className="text-purple-300 font-mono text-xs break-all">
              {output.destination_pubkey}
            </code>
            <CopyButton value={output.destination_pubkey} />
          </div>
        </div>

        {output.anchor_hint && (
          <div>
            <label className="block text-gray-400 text-xs mb-1">
              Anchor Hint
            </label>
            <div className="flex items-center gap-2">
              <code className="text-blue-300 font-mono text-xs">
                {output.anchor_hint.slice(0, 32)}...
              </code>
              <CopyButton value={output.anchor_hint} />
            </div>
          </div>
        )}

        {showBlockInfo && output.block_hash && (
          <div>
            <label className="block text-gray-400 text-xs mb-1">Block</label>
            <Link
              to={`/blocks/${output.block_hash}`}
              className="text-primary hover:underline text-sm"
            >
              DAA: {output.block_daa_score?.toLocaleString()}
            </Link>
          </div>
        )}

        {showTxLink && output.transaction_id && (
          <div>
            <label className="block text-gray-400 text-xs mb-1">Transaction</label>
            <Link
              to={`/transactions/${output.transaction_id}`}
              className="text-primary hover:underline font-mono text-xs"
            >
              {output.transaction_id.slice(0, 16)}...
            </Link>
          </div>
        )}

        <div className="flex gap-2 pt-1">
          {output.is_spent ? (
            <span className="text-red-400 text-sm">Spent</span>
          ) : (
            <span className="text-green-400 text-sm">Unspent</span>
          )}
        </div>
      </div>
    </div>
  );
}

function CopyButton({ value }: { value: string }) {
  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(value);
    } catch {
      // Fallback for older browsers - execCommand is deprecated but kept for compatibility
      console.warn("navigator.clipboard not available, using deprecated execCommand fallback");
      const textarea = document.createElement("textarea");
      textarea.value = value;
      document.body.appendChild(textarea);
      try {
        textarea.select();
        document.execCommand("copy");
      } finally {
        document.body.removeChild(textarea);
      }
    }
  };

  return (
    <button
      onClick={handleCopy}
      className="p-1 hover:bg-gray-700 rounded text-gray-400 hover:text-white transition-colors"
      title="Copy to clipboard"
    >
      <svg
        xmlns="http://www.w3.org/2000/svg"
        width="14"
        height="14"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        <rect x="9" y="9" width="13" height="13" rx="2" ry="2" />
        <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
      </svg>
    </button>
  );
}

export default StealthOutputCard;
