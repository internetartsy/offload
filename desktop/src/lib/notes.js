import { marked } from "marked";
import DOMPurify from "dompurify";

// Release notes arrive as Markdown in the update's `body`. Turn them into
// safe HTML for the update banner. Links and pictures are dropped (their text
// stays): a note should never send someone to a page or load anything.

const ALLOWED = ["p", "ul", "ol", "li", "strong", "em", "code", "pre", "h1", "h2", "h3", "h4", "br", "blockquote", "del"];

/** Markdown release notes to sanitised HTML; "" when there's nothing to show. */
export function releaseNotes(body) {
  if (typeof body !== "string" || !body.trim()) return "";
  const html = marked.parse(body, { async: false, gfm: true, breaks: false });
  return DOMPurify.sanitize(html, { ALLOWED_TAGS: ALLOWED, ALLOWED_ATTR: [], KEEP_CONTENT: true }).trim();
}
