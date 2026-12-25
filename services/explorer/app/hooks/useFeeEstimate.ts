import { useQuery } from "@tanstack/react-query";
import { getFeeEstimate } from "../api/qaspa-api-client";

export const useFeeEstimate = () => {
  const query = useQuery({
    queryKey: ["fee-estimate"],
    queryFn: getFeeEstimate,
    retry: false,
    refetchInterval: 10000,
  });

  // A failed refetch retains cached data in React Query. It is no longer a
  // current recommendation once the API has reported that it is unavailable.
  return { ...query, data: query.isError ? undefined : query.data };
};
