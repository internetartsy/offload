import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";

// Like a Mac app: no web context menu (Reload, Inspect…) except where text
// can be edited or copied.
window.addEventListener("contextmenu", (e) => {
  const target = /** @type {Element} */ (e.target);
  if (!target.closest?.("input, textarea, code, pre, [contenteditable]")) e.preventDefault();
});

export default mount(App, { target: document.getElementById("app") });
