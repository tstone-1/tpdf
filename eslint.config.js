// ESLint flat config. Run with `npm run lint`; the `lint` gate in
// `scripts/gates.py` runs it with `--max-warnings 0`.
// Type-aware typescript-eslint rules plus eslint-plugin-svelte. Prettier formats
// src/ since 2026-12-06 (the `format` gate); none of the rule sets here has a
// layout rule, so no rule is switched off on its behalf.
import js from "@eslint/js";
import svelte from "eslint-plugin-svelte";
import globals from "globals";
import tseslint from "typescript-eslint";

export default tseslint.config(
  {
    // ESLint does not read .gitignore; these are the ignored trees that hold
    // JavaScript (build output, old release checkouts, the Rust side).
    ignores: [
      "dist/**",
      "scratch/**",
      "target/**",
      "src-tauri/**",
      "vendor/**",
      "testdata/**",
      ".mutations/**",
      ".claude/**",
    ],
  },
  js.configs.recommended,
  ...tseslint.configs.recommendedTypeChecked,
  ...svelte.configs.recommended,
  {
    languageOptions: {
      globals: {
        ...globals.browser,
        ...globals.node,
        // A Vite `define` (vite.config.ts), replaced at build time and
        // declared for TypeScript in src/vite-env.d.ts.
        __TPDF_CHECKS__: "readonly",
      },
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
        extraFileExtensions: [".svelte"],
      },
    },
    linterOptions: { reportUnusedDisableDirectives: "error" },
    rules: {
      "@typescript-eslint/no-unused-vars": [
        "error",
        { argsIgnorePattern: "^_", varsIgnorePattern: "^_", destructuredArrayIgnorePattern: "^_" },
      ],
      eqeqeq: ["error", "always", { null: "ignore" }],
      // Case labels that share a body carry a comment each, saying why that
      // kind belongs to the group (markband.ts); that is not a fall-through.
      "no-fallthrough": ["error", { allowEmptyCase: true }],
      // An async function without await is harmless; a missing await at a call
      // site is what hurts, and no-floating-promises catches that.
      "@typescript-eslint/require-await": "off",
      // Flags every Map/Set in a .svelte.ts file, including private bookkeeping
      // fields that are non-reactive on purpose. SvelteMap there would fire
      // effects on every write.
      "svelte/prefer-svelte-reactivity": "off",
      // `{"\n"}` puts a real line break into the text (the error lines in
      // App.svelte); Svelte collapses a literal newline in markup to a space.
      "svelte/no-useless-mustaches": ["error", { ignoreStringEscape: true }],
      // In a Tauri WebView, window.confirm/alert/prompt are async replacements
      // that return a Promise, while lib.dom types them as synchronous, so
      // `if (!confirm(...))` type-checks and never asks. Use the dialog plugin.
      "no-restricted-globals": [
        "error",
        {
          name: "confirm",
          message: "Use ask/confirm from @tauri-apps/plugin-dialog and await it.",
        },
        { name: "alert", message: "Use message from @tauri-apps/plugin-dialog and await it." },
        { name: "prompt", message: "Tauri has no prompt; build a dialog in the page." },
      ],
      "no-restricted-properties": [
        "error",
        { object: "window", property: "confirm", message: "Use @tauri-apps/plugin-dialog." },
        { object: "window", property: "alert", message: "Use @tauri-apps/plugin-dialog." },
        { object: "window", property: "prompt", message: "Tauri has no prompt." },
      ],
    },
  },
  {
    files: ["**/*.svelte", "**/*.svelte.ts", "**/*.svelte.js"],
    languageOptions: {
      parserOptions: { parser: tseslint.parser },
    },
  },
  {
    // typescript-eslint cannot resolve the prop types of a .svelte component
    // imported into another .svelte file, so callbacks passed as props read as
    // `any`. svelte-check types those props; these rules would only report the
    // parser's blind spot.
    files: ["**/*.svelte"],
    rules: {
      "@typescript-eslint/no-unsafe-assignment": "off",
      "@typescript-eslint/no-unsafe-member-access": "off",
      "@typescript-eslint/no-unsafe-call": "off",
      "@typescript-eslint/no-unsafe-return": "off",
      "@typescript-eslint/no-unsafe-argument": "off",
    },
  },
  {
    // Mocks and JSON fixtures are untyped by nature.
    files: ["**/*.test.ts"],
    rules: {
      "@typescript-eslint/no-unsafe-assignment": "off",
      "@typescript-eslint/no-unsafe-member-access": "off",
      "@typescript-eslint/no-unsafe-call": "off",
      "@typescript-eslint/no-unsafe-return": "off",
      "@typescript-eslint/no-unsafe-argument": "off",
      "@typescript-eslint/no-explicit-any": "off",
      // `expect(fake.method).toHaveBeenCalled()` hands a vi.fn() to expect
      // unbound by design; every report in a test file was that shape.
      "@typescript-eslint/unbound-method": "off",
      // Tauri's invoke rejects with the backend's sentence, a string, and the
      // fakes reproduce exactly that.
      "@typescript-eslint/only-throw-error": "off",
      "@typescript-eslint/prefer-promise-reject-errors": "off",
    },
  },
  {
    // Plain JS outside the tsconfig (the site's download script, a spike
    // page's probe, the svelte-check wrapper, the Svelte config), and the
    // declaration files that type two of them for their tests: lint without
    // type information.
    files: ["**/*.{js,mjs,cjs}", "site/*.d.ts", "scripts/*.d.ts"],
    ...tseslint.configs.disableTypeChecked,
  },
);
