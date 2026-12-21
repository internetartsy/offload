import { describe, expect, it } from "vitest";
import { GUIDE_KEY, guideSeen, markGuideSeen, STEPS } from "./guide.js";

function memory() {
  const m = new Map();
  return { getItem: (k) => (m.has(k) ? m.get(k) : null), setItem: (k, v) => m.set(k, String(v)) };
}

describe("first-run guide", () => {
  it("is unseen until marked, then seen", () => {
    const s = memory();
    expect(guideSeen(s)).toBe(false);
    markGuideSeen(s);
    expect(guideSeen(s)).toBe(true);
    expect(s.getItem(GUIDE_KEY)).toBe("seen");
  });

  it("never throws when storage is switched off", () => {
    const broken = {
      getItem() {
        throw new Error("denied");
      },
      setItem() {
        throw new Error("denied");
      },
    };
    expect(guideSeen(broken)).toBe(false);
    expect(() => markGuideSeen(broken)).not.toThrow();
  });

  it("has a title and words for every stop", () => {
    for (const s of STEPS) {
      expect(s.element).toBeTruthy();
      expect(s.popover.title.length).toBeGreaterThan(3);
      expect(s.popover.description.length).toBeGreaterThan(10);
    }
  });
});
