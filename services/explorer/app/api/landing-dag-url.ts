/** The proxied API base already includes /api; direct service origins do not. */
export function landingDagUrl(apiBase: string): string {
  const base = apiBase.replace(/\/+$/, "");
  return base === "/api" ? "/api/landing-dag" : `${base}/api/landing-dag`;
}
