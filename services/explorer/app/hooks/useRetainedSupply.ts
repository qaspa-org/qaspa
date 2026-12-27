import { api } from "../api/http";
import { parseSompi } from "../utils/sompi";
import { useQuery, type QueryKey } from "@tanstack/react-query";
import { useEffect, useState } from "react";

type Verified = { identity: string; value: bigint };

/** Keep only the last verified amount for the same chain. The label remains separate from the value. */
export function useRetainedSupply(
  identity: string | undefined,
  fundsClaim: boolean,
  allowRetained: boolean,
  atCheckpoint: (key: QueryKey) => boolean,
) {
  const queryKey = ["coinSupply", identity] as const;
  const query = useQuery({
    queryKey,
    queryFn: async ({ signal }) => {
      const { data } = await api.get<{ circulatingSompi: string }>("/info/coinsupply", { signal });
      return parseSompi(data.circulatingSompi);
    },
    enabled: fundsClaim && !!identity,
    // A new successful response can have the same amount; checkpoint qualification still needs a render.
    notifyOnChangeProps: "all",
  });
  const verified = !!identity && fundsClaim && query.isSuccess && query.data !== undefined && atCheckpoint(queryKey);
  const [last, setLast] = useState<Verified>();
  useEffect(() => {
    if (!identity) return; // temporarily unknown: hide, but do not discard the scoped sample
    if (!allowRetained) {
      setLast(undefined);
    } else if (verified && query.data !== undefined) {
      const value = query.data;
      setLast((prior) => prior?.identity === identity && prior.value === value ? prior : { identity, value });
    } else {
      setLast((prior) => prior?.identity === identity ? prior : undefined);
    }
  }, [identity, allowRetained, verified, query.data]);

  return {
    value: verified ? query.data : allowRetained && last?.identity === identity ? last?.value : undefined,
    current: verified,
    loading: query.isLoading,
  };
}
