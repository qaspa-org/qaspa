import { index, route, type RouteConfig } from "@react-router/dev/routes";

export default [
  index("routes/home.tsx"),
  route("dag", "./routes/dag.tsx"),
  route("blocks", "./routes/blocks.tsx"),
  route("blocks/:blockId", "./routes/blockdetails.tsx"),
  route("blocks/:blockId/stealth", "./routes/blockstealth.tsx"),
  route("transactions", "./routes/transactions.tsx"),
  route("transactions/:transactionId", "./routes/transactiondetails.tsx"),
  route("addresses", "./routes/addresses.tsx"),
  route("addresses/:address", "./routes/addressdetails.tsx"),

  // Stage A stealth routes: each answers 404 unless STAGE_A_PRIVACY (utils/qaspa.ts)
  route("stealth", "./routes/stealth.tsx"),
  route("stealth/scan", "./routes/stealthscan.tsx"),

  // Mempool route
  route("mempool", "./routes/mempool.tsx"),

  route("analytics", "./routes/analytics.tsx"),

  route("*", "./routes/notfound.tsx"),

  // Add redirecting routes
  route("txs", "./routes/txs.tsx"),
  route("txs/:id", "./routes/txsdetails.tsx"),
] satisfies RouteConfig;
