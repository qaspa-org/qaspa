import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, it } from "vitest";
import { api } from "../api/http";
import { getFeeEstimate, type FeeEstimate } from "../api/qaspa-api-client";
import { useFeeEstimate } from "./useFeeEstimate";

const originalAdapter = api.defaults.adapter;
afterEach(() => { api.defaults.adapter = originalAdapter; });

it("withdraws a cached recommendation when the next estimate is unavailable", async () => {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, refetchOnMount: false, gcTime: Infinity } },
  });
  const estimate: FeeEstimate = {
    available: true,
    priority_bucket: { low: 2, normal: 4, high: 8 },
    mempool_size: 3,
    last_updated: "2026-12-13T00:00:00Z",
  };
  let available = true;
  api.defaults.adapter = async (config) => ({
    data: JSON.stringify(available ? estimate : {
      available: false, reason: "fee-estimate-unavailable",
    }),
    status: 200, statusText: "OK", headers: {}, config,
  });
  const query = { queryKey: ["fee-estimate"], queryFn: getFeeEstimate };
  function Recommendation() {
    const { data } = useFeeEstimate();
    return createElement("span", null, data ? `${data.priority_bucket.high} sompi/g` : "Unavailable");
  }
  const render = () => renderToStaticMarkup(createElement(
    QueryClientProvider, { client }, createElement(Recommendation),
  ));

  try {
    await client.fetchQuery(query);
    expect(render()).toBe("<span>8 sompi/g</span>");
    available = false;
    await expect(client.fetchQuery(query)).rejects.toThrow("fee-estimate-unavailable");
    // Exercise the actual cached-success/refetch-error state, not an empty cache.
    expect(client.getQueryData(query.queryKey)).toEqual(estimate);
    expect(render()).toBe("<span>Unavailable</span>");
  } finally {
    client.clear();
  }
});
