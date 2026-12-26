import Tooltip, { TooltipDisplayMode } from "../Tooltip";
import { useIndexState } from "../hooks/useIndexState";
import { type IndexState, indexStateText } from "../utils/indexState";
import { type OutputKind, type TxKind, knownProfile, networkKind, outputKind, paymentSuiteLabel, type ScriptLike } from "../utils/qaspa";
import type { ReactNode } from "react";

export type TagTone = "ok" | "warn" | "bad" | "pq" | "neutral";

const TONES: Record<TagTone, string> = {
  ok: "border-green-600/30 bg-green-50 text-green-800 dark:border-green-400/30 dark:bg-green-900/30 dark:text-green-300",
  warn: "border-amber-600/30 bg-amber-50 text-amber-800 dark:border-amber-400/30 dark:bg-amber-900/30 dark:text-amber-300",
  bad: "border-red-600/30 bg-red-50 text-red-800 dark:border-red-400/30 dark:bg-red-900/30 dark:text-red-300",
  pq: "border-purple-600/30 bg-purple-50 text-purple-800 dark:border-purple-400/30 dark:bg-purple-900/30 dark:text-purple-200",
  neutral: "border-gray-300 bg-gray-50 text-gray-700 dark:border-slate-500 dark:bg-slate-700 dark:text-gray-200",
};

/** One status label: the text always says the status (color only repeats it); `tip` explains where it comes from. */
export const Tag = ({
  tone,
  tip,
  children,
  testId,
}: {
  tone: TagTone;
  tip?: string;
  children: ReactNode;
  testId?: string;
}) => {
  const tag = (
    <span
      data-testid={testId ?? "tag"}
      className={`inline-flex min-h-5 items-center rounded-md border px-1.5 text-sm font-medium whitespace-nowrap ${TONES[tone]}`}
    >
      {children}
    </span>
  );
  return tip ? (
    <Tooltip message={tip} display={TooltipDisplayMode.Hover} multiLine>
      {tag}
    </Tooltip>
  ) : (
    tag
  );
};

export const Tags = ({ children }: { children: ReactNode }) => (
  <span className="inline-flex flex-wrap items-center gap-1 align-middle">{children}</span>
);

export const AcceptanceTag = ({ accepted, testId }: { accepted: boolean; testId?: string }) =>
  accepted ? (
    <Tag tone="ok" testId={testId} tip="Accepted by a block of the selected chain, as indexed.">
      Accepted
    </Tag>
  ) : (
    <Tag
      tone="bad"
      testId={testId}
      tip="Not accepted by the current selected chain: it was never accepted, or a reorg removed its accepting block. It may still be accepted later."
    >
      Not accepted
    </Tag>
  );

const TX_KIND: Record<TxKind, [TagTone, string, string]> = {
  mining_reward: ["neutral", "Mining Reward", "A coinbase transaction: newly mined coins and fees paid to the miner."],
  pq_payment: [
    "pq",
    "PQ Payment",
    "Every input spends and every output creates a compact ML-DSA payment output.",
  ],
  unknown: ["neutral", "Unknown type", "Not every input or output could be classified from the indexed data."],
};
export const TxKindTag = ({ kind }: { kind: TxKind }) => (
  <Tag tone={TX_KIND[kind][0]} tip={TX_KIND[kind][2]} testId="tx-kind">
    {TX_KIND[kind][1]}
  </Tag>
);

const OUTPUT_KIND: Record<OutputKind, [TagTone, string, string]> = {
  pq: [
    "pq",
    "PQ Output",
    "Script version 1 commitment to a profile-specific ML-DSA public key.",
  ],
  stealth: ["neutral", "Stealth", "A Stage A stealth output."],
  unsupported: ["warn", "Unsupported", "A script class this network profile does not support for payments."],
  unknown: ["neutral", "Unknown", "The script could not be classified from the indexed data."],
};
export const OutputTag = ({ output }: { output: ScriptLike }) => {
  const { ready } = useIndexState();
  const kind = outputKind(output);
  const [tone, text, tip] = OUTPUT_KIND[kind];
  return (
    <Tag tone={tone} tip={`${tip} Script class: ${output.script_public_key_type || "none"}.`} testId="output-kind">
      {text}
      {kind === "pq" && paymentSuiteLabel(knownProfile(ready?.coverage))}
    </Tag>
  );
};

export const SpentTag = ({ spent }: { spent: boolean }) => (
  <Tag
    tone="neutral"
    testId="output-spent"
    tip={
      spent
        ? "Spent by an accepted transaction of the selected chain."
        : "Not spent by any accepted transaction of the selected chain, as indexed."
    }
  >
    {spent ? "Spent" : "Unspent"}
  </Tag>
);

export const MaturityTag = ({ state, maturityDaa }: { state: "immature" | "mature" | null; maturityDaa?: number }) =>
  state === null ? (
    <Tag
      tone="neutral"
      testId="maturity"
      tip="The coinbase maturity of this network or the current DAA score is not known."
    >
      Maturity unknown
    </Tag>
  ) : (
    <Tag
      tone={state === "mature" ? "ok" : "warn"}
      testId="maturity"
      tip={`A mining reward can be spent ${maturityDaa} DAA after the block that accepted it.`}
    >
      {state === "mature" ? "Mature" : "Immature"}
    </Tag>
  );

/** The network the API's index belongs to, as the node names it. */
export const NetworkTag = () => {
  const { ready } = useIndexState();
  const name = ready?.coverage?.network_name;
  return (
    <Tag
      tone="pq"
      testId="network"
      tip={name ? `Network name reported by the indexed node: ${name}` : "The network is not known yet."}
    >
      {networkKind(name)}
    </Tag>
  );
};

const INDEX_TAG: Record<IndexState, [TagTone, string]> = {
  ready: ["ok", "Index current"],
  loading: ["neutral", "Checking index"],
  unavailable: ["bad", "Index unavailable"],
  wrong_chain: ["bad", "Wrong chain"],
  node_unavailable: ["warn", "Node unavailable"],
  incomplete_history: ["warn", "History incomplete"],
  unverified_chain: ["warn", "Chain unverified"],
  stale: ["warn", "Index stale"],
  not_ready: ["warn", "Index not ready"],
};
export const IndexTag = ({ state }: { state: IndexState }) => {
  const { ready } = useIndexState();
  return (
    <Tag
      tone={INDEX_TAG[state][0]}
      testId="index-tag"
      tip={
        state === "ready"
          ? "The index is complete and current for the expected chain."
          : indexStateText(state, ready)
      }
    >
      {INDEX_TAG[state][1]}
    </Tag>
  );
};
