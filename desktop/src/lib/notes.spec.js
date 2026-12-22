import { describe, expect, it } from "vitest";
import { releaseNotes } from "./notes.js";

describe("releaseNotes", () => {
  it("is empty when there are no notes", () => {
    expect(releaseNotes(undefined)).toBe("");
    expect(releaseNotes(null)).toBe("");
    expect(releaseNotes("   \n")).toBe("");
  });

  it("keeps lists, emphasis and headings", () => {
    const html = releaseNotes("## Fixed\n\n- Resumes after **Wi-Fi drops**\n- Faster `MP4` checks");
    expect(html).toContain("<h2>Fixed</h2>");
    expect(html).toContain("<li>Resumes after <strong>Wi-Fi drops</strong></li>");
    expect(html).toContain("<code>MP4</code>");
  });

  it("drops links and pictures but keeps their words", () => {
    const html = releaseNotes("See [the guide](https://example.com/x) ![shot](https://example.com/a.png)");
    expect(html).not.toMatch(/<a|href|<img|src=/);
    expect(html).toContain("the guide");
  });

  it("removes scripts, handlers and raw HTML tricks", () => {
    const html = releaseNotes('<script>alert(1)</script><p onclick="x()">Hi</p><iframe src="https://e.com"></iframe>');
    expect(html).not.toMatch(/script|onclick|iframe|alert/);
    expect(html).toContain("Hi");
  });
});
