import { useIndexRefresh, useIndexState } from "./hooks/useIndexState";
import { indexStateText } from "./utils/indexState";

/** Keeps indexed views refreshed from socket hints and shows why the index is not ready, if it is not. */
export function IndexStatus() {
  const { state, ready } = useIndexState();
  useIndexRefresh(state, ready);
  if (state === "ready" || state === "loading") return null;
  return (
    <div
      role="status"
      data-testid="index-status"
      data-state={state}
      className="w-full max-w-[1600px] rounded-2xl bg-amber-50 px-4 py-2 text-amber-800 dark:bg-amber-900/30 dark:text-amber-200"
    >
      {indexStateText(state, ready)}
    </div>
  );
}
