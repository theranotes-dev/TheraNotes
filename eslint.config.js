import js from "@eslint/js";
import svelte from "eslint-plugin-svelte";
import globals from "globals";
import ts from "typescript-eslint";
import prettier from "eslint-config-prettier";

export default ts.config(
  {
    ignores: [
      "build/",
      ".svelte-kit/",
      "node_modules/",
      "src-tauri/",
      "packaging/",
      "static/",
    ],
  },
  js.configs.recommended,
  ...ts.configs.recommended,
  ...svelte.configs.recommended,
  // 排版交給 Prettier，關掉與它衝突的規則
  prettier,
  ...svelte.configs.prettier,
  {
    languageOptions: {
      globals: { ...globals.browser, ...globals.node },
    },
  },
  {
    // 現有畫面裡既有的問題先列為警告，不擋 PR；2.0 的畫面改寫完成後再調回錯誤。
    // 新寫的程式請不要新增這幾類警告。
    rules: {
      "@typescript-eslint/no-explicit-any": "warn",
      "@typescript-eslint/no-unused-vars": "warn",
      "svelte/require-each-key": "warn",
      "svelte/prefer-svelte-reactivity": "warn",
    },
  },
  {
    files: ["**/*.svelte", "**/*.svelte.ts", "**/*.svelte.js"],
    languageOptions: {
      parserOptions: {
        parser: ts.parser,
        extraFileExtensions: [".svelte"],
      },
    },
  },
);
