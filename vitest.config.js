import { defineConfig } from 'vitest/config';
import { sveltekit } from '@sveltejs/kit/vite';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';

// 前端測試的設定：把 .svelte 元件編譯出來，在 jsdom 裡執行。
// 測試檔放在被測的檔案旁邊，命名為 *.test.ts。
export default defineConfig({
  plugins: [
    sveltekit({ preprocess: [vitePreprocess()], router: { type: 'hash' } }),
    svelteTesting()
  ],
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.ts'],
    setupFiles: ['./src/test-setup.ts']
  }
});
