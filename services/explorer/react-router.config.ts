import type { Config } from "@react-router/dev/config";

export default {
  // Config options...
  // Server-side render by default, to enable SPA mode set this to `false`
  ssr: true,
  // The front page links every new block; without this each link asks the server for the route list again
  routeDiscovery: { mode: "initial" },
} satisfies Config;
