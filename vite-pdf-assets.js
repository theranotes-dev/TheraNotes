// @ts-expect-error 專案沒有安裝 Node.js 的型別
import { createReadStream, readdirSync, readFileSync } from 'node:fs';
// @ts-expect-error 專案沒有安裝 Node.js 的型別
import { dirname, join } from 'node:path';
// @ts-expect-error 專案沒有安裝 Node.js 的型別
import { fileURLToPath } from 'node:url';

// 附件預覽用的 pdf.js 另外需要幾組檔案：中日韓文字的對照表、PDF 沒有內嵌時代用的字型、
// 掃描檔常見的圖片解碼器。pdf.js 執行時以網址讀取，所以照原本的檔名放在 pdfjs/ 底下，
// 開發時由 vite 直接提供，建置時複製進輸出的資料夾。檔案都來自 node_modules，不放進版本庫。
const PACKAGE = dirname(fileURLToPath(import.meta.resolve('pdfjs-dist/package.json')));

/** @type {Record<string, (name: string) => boolean>} */
const FOLDERS = {
  cmaps: () => true,
  standard_fonts: () => true,
  iccs: () => true,
  // 內容安全政策不允許 WebAssembly，只帶純 JavaScript 的版本
  wasm: (name) => name.endsWith('_nowasm_fallback.js') || /^LICENSE_.*(JBIG2|OPENJPEG)$/.test(name)
};

const files = Object.entries(FOLDERS).flatMap(([folder, wanted]) =>
  readdirSync(join(PACKAGE, folder))
    .filter(wanted)
    .map((/** @type {string} */ name) => `${folder}/${name}`)
);

/** @returns {import('vite').Plugin} */
export function pdfAssets() {
  let ssr = false;
  return {
    name: 'theranotes-pdf-assets',
    configResolved(config) {
      ssr = Boolean(config.build.ssr);
    },
    configureServer(server) {
      server.middlewares.use('/pdfjs/', (request, response, next) => {
        const { url } = /** @type {{ url?: string }} */ (request);
        const name = (url ?? '').split('?')[0].replace(/^\//, '');
        if (!files.includes(name)) return next();
        response.setHeader(
          'Content-Type',
          name.endsWith('.js') ? 'text/javascript' : 'application/octet-stream'
        );
        createReadStream(join(PACKAGE, name)).pipe(response);
      });
    },
    generateBundle() {
      if (ssr || (this.environment && this.environment.name !== 'client')) return;
      for (const name of files) {
        this.emitFile({
          type: 'asset',
          fileName: `pdfjs/${name}`,
          source: readFileSync(join(PACKAGE, name))
        });
      }
    }
  };
}
