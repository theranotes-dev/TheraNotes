import adapter from '@sveltejs/adapter-static'; // 用於 Tauri 的靜態建置
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import preprocess from 'svelte-preprocess';

/** @type {import('@sveltejs/kit').Config} */
const config = {
  // [關鍵！] 告訴 Svelte 使用我們的預處理器
  preprocess: [
    vitePreprocess(),
    preprocess({
      postcss: true, // 啟用 PostCSS，Tailwind 就會在這裡運作
    }),
  ],

  kit: {
    adapter: adapter(),
  }
};

export default config;