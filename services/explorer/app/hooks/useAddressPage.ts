import type { ListState } from "../utils/paging";
import { listState } from "../utils/paging";
import { useIndexState } from "./useIndexState";
import { useQuery } from "@tanstack/react-query";
import type { AxiosError } from "axios";

type PageKey = [string, { address: string; page: number; size: number }];

/**
 * One page of a list of an address. While another page of the same address loads, the previous answer supplies only
 * the total (`isPlaceholderData`): its rows are never shown under the new page number.
 */
export const useAddressPage = <T>(queryKey: PageKey, queryFn: () => Promise<{ rows: T[]; total: number }>) =>
  useQuery({
    queryKey,
    queryFn,
    placeholderData: (previous, query) =>
      (query?.queryKey as PageKey | undefined)?.[1].address === queryKey[1].address ? previous : undefined,
  });

/** What the list may claim (see listState), for a query from useAddressPage. */
export const pageState = <T>(
  query: ReturnType<typeof useAddressPage<T>>,
  queryKey: PageKey,
  { state, ready, current }: ReturnType<typeof useIndexState>,
  capability: Parameters<typeof listState>[2],
): ListState =>
  listState(
    {
      data: query.data && { total: query.data.total, rows: query.data.rows.length },
      isPlaceholderData: query.isPlaceholderData,
      isError: query.isError,
      isPaused: query.fetchStatus === "paused",
      status: (query.error as AxiosError | null)?.response?.status,
    },
    { state, ready, current: current(queryKey) },
    capability,
  );
