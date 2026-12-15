import { COIN } from "../utils/qaspa";
import { formatSompi } from "../utils/sompi";

/** An exact amount: every significant sompi digit, grouped, with the coin symbol. */
export const Amount = ({ sompi, signed, testId }: { sompi: bigint; signed?: boolean; testId?: string }) => (
  <span className="whitespace-nowrap">
    <span data-testid={testId}>{formatSompi(sompi, { group: true, minDecimals: 2, signed })}</span>
    <span className="text-gray-500 dark:text-gray-400"> {COIN}</span>
  </span>
);
