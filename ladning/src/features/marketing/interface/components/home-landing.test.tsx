import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { HomeBenchmark } from "./home-benchmark";
import { HomeFeatures } from "./home-features";

describe("Qaspa landing presentation", () => {
  it("keeps controlled-pilot provenance next to the headline numbers", () => {
    const html = renderToStaticMarkup(<HomeBenchmark />);
    expect(html).toContain("1.5M+");
    expect(html).toContain("1,512,200");
    expect(html).toContain("Read the report");
    expect(html).toContain("Not a public network");
  });

  it("does not end visible landing headings with a period", () => {
    const html = renderToStaticMarkup(<HomeFeatures />);
    const headings = [...html.matchAll(/<h[2-6][^>]*>(.*?)<\/h[2-6]>/gs)];
    expect(headings.length).toBeGreaterThan(0);
    for (const [, heading] of headings) {
      if (heading === undefined) throw new Error("Missing heading capture");
      expect(heading.replace(/<[^>]*>/g, "").trim()).not.toMatch(/\.$/);
    }
  });

  it("contrasts the legacy migration path with post-quantum keys from genesis", () => {
    const html = renderToStaticMarkup(<HomeFeatures />);
    expect(html).toContain("Existing popular blockchains");
    expect(html).toContain("Post-quantum from genesis");
    expect(html).toContain("No legacy keys to migrate");
  });
});
