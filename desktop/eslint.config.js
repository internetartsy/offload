import js from "@eslint/js";
import svelte from "eslint-plugin-svelte";
import globals from "globals";

// `npm run lint`: catches real mistakes (unused or undefined names, unsafe
// Svelte patterns). Formatting is left alone.
export default [
  {
    ignores: ["dist/**", "coverage/**", "node_modules/**", "src-tauri/**", "src/lib/paraglide/**", "public/**"],
  },
  js.configs.recommended,
  ...svelte.configs.recommended,
  {
    languageOptions: {
      ecmaVersion: "latest",
      sourceType: "module",
      globals: { ...globals.browser, ...globals.node },
    },
    rules: {
      "no-unused-vars": ["error", { argsIgnorePattern: "^_", varsIgnorePattern: "^_", caughtErrors: "none" }],
    },
  },
];
