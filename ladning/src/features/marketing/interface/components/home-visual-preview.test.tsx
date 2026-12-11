// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { HomeVisualPreview } from "./home-visual-preview";

afterEach(() => cleanup());

describe("HomeVisualPreview", () => {
  it("starts with a concise severity list, not raw code", () => {
    render(<HomeVisualPreview />);
    expect(screen.getByText("ML-DSA payment authorization")).toBeTruthy();
    expect(screen.getByText("Independent monetary history")).toBeTruthy();
    expect(screen.getByText("Open proof-of-work participation")).toBeTruthy();
    expect(
      screen
        .getByRole("button", { name: "Ownership" })
        .getAttribute("aria-pressed"),
    ).toBe("true");
    expect(screen.queryByText("Genesis")).toBeNull();
  });

  it("switches the meaningful product examples with real buttons", () => {
    render(<HomeVisualPreview />);
    fireEvent.click(screen.getByRole("button", { name: "Lifecycle" }));
    expect(screen.getByText("Genesis")).toBeTruthy();
    expect(screen.getByText("Pay")).toBeTruthy();
    expect(screen.queryByText("ML-DSA payment authorization")).toBeNull();
    expect(
      screen
        .getByRole("button", { name: "Lifecycle" })
        .getAttribute("aria-pressed"),
    ).toBe("true");

    fireEvent.click(screen.getByRole("button", { name: "Architecture" }));
    expect(screen.getByText("Your keys")).toBeTruthy();
    expect(screen.getByText("Owner-controlled recovery")).toBeTruthy();
    expect(
      screen
        .getByRole("button", { name: "Architecture" })
        .getAttribute("aria-pressed"),
    ).toBe("true");
  });
});
