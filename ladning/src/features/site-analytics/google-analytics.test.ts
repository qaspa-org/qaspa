import { runInNewContext } from "node:vm";
import { describe, expect, it } from "vitest";
import { googleAnalyticsMeasurementId, googleAnalyticsScript } from "./google-analytics";

function runTag(hostname: string) {
  const appended: { async?: boolean; src?: string }[] = [];
  const window: { location: { hostname: string }; dataLayer?: IArguments[] } = { location: { hostname } };
  const document = { createElement: () => ({}), head: { appendChild: (script: object) => appended.push(script) } };
  runInNewContext(googleAnalyticsScript, { window, document });
  return { appended, events: window.dataLayer?.map(event => Array.from(event)) };
}

describe("Google Analytics loader", () => {
  it.each(["qaspa.tech", "docs.qaspa.tech"])("loads one tag on %s", hostname => {
    const { appended, events } = runTag(hostname);
    expect(appended).toEqual([{ async: true, src: `https://www.googletagmanager.com/gtag/js?id=${googleAnalyticsMeasurementId}` }]);
    expect(events?.map(event => event[0])).toEqual(["js", "config"]);
    expect(events?.[1]?.[1]).toBe(googleAnalyticsMeasurementId);
  });

  it.each(["preview.qaspa.tech", "localhost", "qaspa.tech.example.com"])("does not load on %s", hostname => {
    expect(runTag(hostname)).toEqual({ appended: [], events: undefined });
  });
});
