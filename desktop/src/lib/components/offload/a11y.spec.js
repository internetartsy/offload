import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render } from "@testing-library/svelte";
import axe from "axe-core";

// Accessibility checks with axe-core, the engine behind most browser
// accessibility tools. jsdom draws nothing, so colour contrast can't be
// measured here and is left off; everything else axe knows is checked.
vi.mock("$lib/updates.js", () => ({ installAndRestart: vi.fn() }));
vi.mock("$lib/native.js", () => ({ copyText: vi.fn() }));

import UpdateBanner from "./UpdateBanner.svelte";
import CopyField from "./CopyField.svelte";
import SignalBars from "./SignalBars.svelte";
import Stepper from "./Stepper.svelte";

async function problems(container) {
  const result = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
  return result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
}

describe("accessibility", () => {
  afterEach(cleanup);

  it("the update banner, with release notes open", async () => {
    const { container } = render(UpdateBanner, {
      props: { update: { body: "- Copies resume\n- Faster checks" }, onLater: () => {} },
    });
    container.querySelector("details")?.setAttribute("open", "");
    expect(await problems(container)).toEqual([]);
  });

  it("a copy field, plain and secret", async () => {
    const { container } = render(CopyField, { props: { label: "Licence key", value: "ABCD-1234", secret: true } });
    expect(await problems(container)).toEqual([]);
  });

  it("the signal bars, read as one picture", async () => {
    const { container } = render(SignalBars, { props: { level: 2 } });
    expect(await problems(container)).toEqual([]);
  });

  it("the connection steps", async () => {
    const { container } = render(Stepper, {
      props: {
        steps: [
          { key: "pair", label: "Pair over Bluetooth", status: "done" },
          { key: "wifi", label: "Join the camera's Wi-Fi", status: "active", detail: "Joining" },
          { key: "list", label: "Read the card", status: "error", detail: "The camera stopped answering" },
          { key: "copy", label: "Copy", status: "pending" },
        ],
      },
    });
    expect(await problems(container)).toEqual([]);
  });
});
