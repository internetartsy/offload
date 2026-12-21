import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/svelte";

// The banner installs through the Tauri updater; tests never reach it.
vi.mock("$lib/updates.js", () => ({ installAndRestart: vi.fn() }));

import UpdateBanner from "./UpdateBanner.svelte";

describe("UpdateBanner", () => {
  afterEach(cleanup);

  it("shows the release notes, sanitised, under What's new", () => {
    render(UpdateBanner, {
      props: { update: { body: "- Copies resume\n- [link](https://e.com)<img src=x onerror=alert(1)>" }, onLater: () => {} },
    });
    expect(screen.getByText("What's new")).toBeTruthy();
    expect(screen.getByText("Copies resume")).toBeTruthy();
    expect(document.querySelector(".release-notes a, .release-notes img")).toBeNull();
  });

  it("has no What's new when the update has no notes", () => {
    render(UpdateBanner, { props: { update: { body: "" }, onLater: () => {} } });
    expect(screen.queryByText("What's new")).toBeNull();
    expect(screen.getByText("A new version of Offload is available.")).toBeTruthy();
  });

  it("waits while a copy is running", () => {
    render(UpdateBanner, { props: { update: {}, busy: true, onLater: () => {} } });
    expect(screen.getByRole("button", { name: "Update now" }).hasAttribute("disabled")).toBe(true);
  });
});
