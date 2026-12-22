import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";

import CommandPalette from "./CommandPalette.svelte";

// jsdom has no layout: bits-ui scrolls the picked item into view and
// watches the list's size.
Element.prototype.scrollIntoView ??= () => {};
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

describe("CommandPalette", () => {
  afterEach(cleanup);

  it("lists the actions and every Settings group", () => {
    render(CommandPalette, { props: { onRun: () => {}, onClose: () => {} } });
    expect(screen.getByText("Find my camera")).toBeTruthy();
    expect(screen.getByText("Cloud backup")).toBeTruthy();
    expect(screen.getByText("About")).toBeTruthy();
  });

  it("runs the picked command and closes", async () => {
    const onRun = vi.fn();
    const onClose = vi.fn();
    render(CommandPalette, { props: { onRun, onClose } });
    await fireEvent.click(screen.getByText("Check for updates"));
    expect(onRun).toHaveBeenCalledWith("updates");
    expect(onClose).toHaveBeenCalled();
  });

  it("leaves out finding a camera while a copy runs", () => {
    render(CommandPalette, { props: { busy: true, onRun: () => {}, onClose: () => {} } });
    expect(screen.queryByText("Find my camera")).toBeNull();
  });
});
