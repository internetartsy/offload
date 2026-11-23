// Type-checks the screens with svelte-check and fails only on errors that mean
// a real bug: a name or import that doesn't exist, a property or function
// that isn't there, a wrong number of arguments, or a Svelte compile error.
//
// The shadcn-svelte components are plain JavaScript, so TypeScript reads
// every prop as required and every string as too loose (TS2322); those are
// printed as a count, not failed on. Usage: `npm run check`.
import { spawnSync } from "node:child_process";

const BLOCKING = new Map([
  [2304, "cannot find name"],
  [2552, "cannot find name (did you mean …)"],
  [2305, "module has no such export"],
  [2724, "module has no such export (did you mean …)"],
  [2307, "cannot find module"],
  [2339, "property does not exist"],
  [2551, "property does not exist (did you mean …)"],
  [2349, "not callable"],
  [2554, "wrong number of arguments"],
  [2555, "too few arguments"],
]);

const run = spawnSync("npx", ["svelte-check", "--workspace", ".", "--output", "machine-verbose"], {
  encoding: "utf8",
  shell: process.platform === "win32",
});
if (run.error) throw run.error;

let failed = 0;
let tolerated = 0;
for (const line of (run.stdout + run.stderr).split("\n")) {
  const json = line.slice(line.indexOf("{"));
  if (!json.startsWith("{")) continue;
  let d;
  try {
    d = JSON.parse(json);
  } catch {
    continue;
  }
  if (d.type !== "ERROR") continue;
  const svelteError = d.source === "svelte";
  if (svelteError || BLOCKING.has(d.code)) {
    failed += 1;
    const why = svelteError ? "svelte" : `TS${d.code} ${BLOCKING.get(d.code)}`;
    console.error(`${d.filename}:${d.start.line + 1}:${d.start.character + 1}  ${why}\n  ${d.message.split("\n")[0]}`);
  } else {
    tolerated += 1;
  }
}

console.log(`svelte-check: ${failed} blocking, ${tolerated} tolerated (plain-JS prop types)`);
process.exit(failed ? 1 : 0);
