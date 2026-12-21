// dependency-cruiser: run `npm run deps`. It enforces the repo's folder rule
// inside the screens: code in src/ imports only from src/ and npm packages,
// never from the engine (src-tauri/), the build scripts or a test file.
/** @type {import('dependency-cruiser').IConfiguration} */
module.exports = {
  forbidden: [
    {
      name: 'screens-stay-in-src',
      comment: 'Screens talk to the engine only through Tauri commands, never by importing its files.',
      severity: 'error',
      from: { path: '^src/' },
      to: { path: '^(src-tauri|scripts|public)/' },
    },
    {
      name: 'no-tests-in-the-app',
      comment: 'App code must never import a test file.',
      severity: 'error',
      from: { path: '^src/', pathNot: '[.](test|spec)[.]js$' },
      to: { path: '[.](test|spec)[.]js$' },
    },
    {
      name: 'not-to-unresolvable',
      comment: 'Every import must point at a file or package that exists.',
      severity: 'error',
      from: {},
      to: { couldNotResolve: true },
    },
    {
      name: 'no-circular',
      comment: 'Two modules that import each other load in an order that is hard to predict.',
      severity: 'error',
      from: {},
      to: { circular: true },
    },
  ],
  options: {
    doNotFollow: { path: 'node_modules' },
    exclude: { path: '^src/lib/paraglide/' },
    tsPreCompilationDeps: false,
    // jsconfig.json holds the $lib alias.
    tsConfig: { fileName: 'jsconfig.json' },
    enhancedResolveOptions: {
      exportsFields: ['exports'],
      conditionNames: ['import', 'svelte', 'browser', 'default'],
      extensions: ['.js', '.svelte', '.json'],
      mainFields: ['svelte', 'module', 'main'],
    },
  },
};
