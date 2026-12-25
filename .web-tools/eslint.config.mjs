import js from "@eslint/js";
import globals from "globals";

export default [
  {
    files: [".web-tools/**/*.mjs"],
    languageOptions: {
      ecmaVersion: 2022,
      sourceType: "module",
      globals: globals.node,
    },
    rules: js.configs.recommended.rules,
  },
  {
    files: [".web-tools/tests/**/*.js"],
    languageOptions: {
      ecmaVersion: 2022,
      sourceType: "module",
      globals: {
        ...globals.node,
        ...globals.browser,
      },
    },
    rules: js.configs.recommended.rules,
  },
  {
    // The shared test starts each browser's clock at the server's (tests/test.js).
    files: [".web-tools/tests/**/*.spec.js"],
    rules: {
      "no-restricted-imports": ["error", {
        paths: [{ name: "@playwright/test", importNames: ["test"], message: "Import test from tests/test.js, which pins the browser's clock." }],
      }],
    },
  },
  {
    files: ["**/app.js", "**/leader.js", "**/usage.js", "**/chant.js"],
    languageOptions: {
      ecmaVersion: 2020,
      sourceType: "script",
      globals: globals.browser,
    },
    rules: js.configs.recommended.rules,
  },
  {
    files: ["**/sw.js"],
    languageOptions: {
      ecmaVersion: 2020,
      sourceType: "script",
      globals: globals.serviceworker,
    },
    rules: js.configs.recommended.rules,
  },
];
