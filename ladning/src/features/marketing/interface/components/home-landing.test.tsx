import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { HomeBenchmark } from "./home-benchmark";
import { HomeFeatures } from "./home-features";
import { HomeVisualPreview } from "./home-visual-preview";

describe("Qaspa landing presentation", () => {
  it("renders ownership principles rather than invented telemetry", () => {
    const html = renderToStaticMarkup(<HomeVisualPreview />);
    expect(html).toContain("Independent monetary history");
    expect(html).toContain("Open proof-of-work participation");
    expect(html.match(/class="rr-home-finding__severity /g)).toHaveLength(3);
    expect(html).toContain("Architecture illustration");
    expect(html).not.toMatch(/<pre(?:\s|>)/);
    expect(html).not.toContain("<code");
    expect(html).toContain("Qaspa");
  });

  it("keeps controlled-pilot provenance next to the headline numbers", () => {
    const html = renderToStaticMarkup(<HomeBenchmark />);
    expect(html).toContain("1.5M+");
    expect(html).toContain("1,512,200");
    expect(html).toContain("Read the qualification receipt");
    expect(html).toContain(
      "Public network, physical ASIC and throughput evidence are separate",
    );
    expect(html).toContain("not public-network performance or live telemetry");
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

  it("keeps planned privacy and numbering-free section headings", () => {
    const html = renderToStaticMarkup(<HomeFeatures />);
    expect(html).not.toMatch(/\d\d \/ /);
    expect(html).toContain("/architecture/authorization.svg");
    expect(html).toContain("Qaspa architecture illustrations");
    expect(html).toContain(
      "The public network and final release parameters are undergoing qualification",
    );
    expect(html).toContain("Optional receiver privacy");
  });
});
