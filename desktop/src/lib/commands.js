// The command palette's actions (⌘K / Ctrl+K). Plain data, so the list can
// be tested without a window; App.svelte runs the one picked.

/** Settings groups, in page order. Their ids are SettingsPanel's GROUPS. */
const SETTINGS = [
  ["settings-general", "General", ["name", "login", "shortcut", "usage"]],
  ["settings-notifications", "Notifications", ["notify", "alert"]],
  ["settings-where", "Where copies go", ["save folder", "second copy", "folders", "verify"]],
  ["settings-cloud", "Cloud backup", ["s3", "drive", "sftp", "upload"]],
  ["settings-apps", "Connected apps", ["final cut", "premiere", "davinci", "resolve", "filmcraft", "capcut", "edits", "export"]],
  ["settings-billing", "Billing", ["plan", "licence", "cameras"]],
  ["settings-storage", "Storage", ["space", "history"]],
  ["settings-about", "About", ["guide", "version"]],
];

/**
 * Everything the palette offers. `busy` (a copy running) leaves out finding
 * a camera, which would start a second search over the running copy.
 * @param {{ busy?: boolean }} [state]
 * @returns {{ id: string, group: string, label: string, keywords: string[] }[]}
 */
export function commands({ busy = false } = {}) {
  const list = [];
  if (!busy) list.push({ id: "find-camera", group: "Actions", label: "Find my camera", keywords: ["scan", "search", "bluetooth", "connect"] });
  list.push(
    { id: "find-clip", group: "Actions", label: "Find a clip", keywords: ["history", "search", "copied"] },
    { id: "updates", group: "Actions", label: "Check for updates", keywords: ["version", "update"] },
    { id: "feedback", group: "Actions", label: "Send feedback", keywords: ["bug", "problem", "help"] },
    { id: "guide", group: "Actions", label: "Show the guide again", keywords: ["tour", "help"] },
    { id: "licences", group: "Actions", label: "Open-source licences", keywords: ["licenses", "credits"] },
    { id: "tab-transfer", group: "Go to", label: "Transfer", keywords: ["home", "camera", "copy"] },
  );
  for (const [id, label, keywords] of SETTINGS) list.push({ id, group: "Settings", label, keywords });
  return list;
}

/** The groups in the order the palette shows them. */
export const GROUPS = ["Actions", "Go to", "Settings"];
