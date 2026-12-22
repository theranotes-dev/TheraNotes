import { defineConfig } from 'vite';
import { sveltekit } from '@sveltejs/kit/vite';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import adapter from '@sveltejs/adapter-static'; // 用於 Tauri 的靜態建置
import { pdfAssets } from './vite-pdf-assets.js';

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(async () => ({
  plugins: [
    // SvelteKit 3 起不再讀取 svelte.config.js，設定改由這裡傳入
    sveltekit({
      // 讓元件內的 <style> 經過 Vite 的 CSS 處理（PostCSS、Tailwind）
      preprocess: [vitePreprocess()],
      adapter: adapter(),
      // 用網址 # 後面那段決定頁面：Tauri 只提供 index.html，個案頁這類帶編號的網址才不會找不到檔案
      router: { type: 'hash' }
    }),
    pdfAssets()
  ],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: 'ws',
          host,
          port: 1421
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ['**/src-tauri/**']
    }
  }
}));
