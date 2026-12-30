import { describe, expect, it } from "vitest";
import { landingDagUrl } from "./landing-dag-url";

describe("landing DAG URL", () => {
  it("uses the proxied endpoint without duplicating its API prefix", () => {
    expect(landingDagUrl("/api")).toBe("/api/landing-dag");
    expect(landingDagUrl("/api/")).toBe("/api/landing-dag");
  });

  it("keeps direct API origins working", () => {
    expect(landingDagUrl("http://127.0.0.1:8080/")).toBe("http://127.0.0.1:8080/api/landing-dag");
  });
});
