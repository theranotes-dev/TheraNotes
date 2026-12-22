# 第三方元件聲明 / Third-Party Notices

TheraNotes 本身以 GPL-3.0-or-later 授權釋出（見 [LICENSE](../LICENSE)）。本檔案列出隨原始碼或安裝檔散布的第三方素材與主要元件。

TheraNotes itself is licensed under GPL-3.0-or-later (see [LICENSE](../LICENSE)). This file lists third-party assets and major components distributed with the source code or the installers.

## Logo 與應用程式圖示 / Logo and application icons

`static/logo.png`、`static/favicon.png`、`docs/logo.svg` 與 `src-tauri/icons/` 下的所有圖示都由 TheraNotes 的作者 Ori_Lee 原創設計，各尺寸的圖示檔由 Logo 經 `tauri icon` 指令產生。它們與本專案一同以 GPL-3.0-or-later 釋出。

The logo (`static/logo.png`, `static/favicon.png`, `docs/logo.svg`) and every icon under `src-tauri/icons/` are original work by Ori_Lee, the author of TheraNotes. The sized icon files are generated from the logo with the `tauri icon` command. They are released under GPL-3.0-or-later together with the project.

## 介面圖示 / User interface icons

介面中的圖示是直接寫在 Svelte 元件裡的 SVG 路徑，來源如下。

The icons in the interface are SVG paths embedded in the Svelte components. They come from:

| 來源 / Source | 用途 / Used for | 授權 / License |
| --- | --- | --- |
| [Heroicons](https://heroicons.com/) v1 (outline), © Tailwind Labs, Inc. | 大多數介面圖示，例如關閉、設定、搜尋、行事曆、下載、警告 / most interface icons, such as close, settings, search, calendar, download and warning | MIT |
| [Material Design Icons](https://github.com/google/material-design-icons), © Google LLC | 實心愛心圖示（`favorite`）/ the filled heart icon (`favorite`) | Apache-2.0 |
| [Feather](https://feathericons.com/), © Cole Bemis | 實心星星圖示（`star` 的外形）/ the filled star icon (the `star` shape) | MIT |
| [Uiverse.io](https://uiverse.io/) 上 vinodjangid07 的刪除按鈕 / the delete button by vinodjangid07 on Uiverse.io | 設計系統的刪除按鈕動畫（`src/lib/design/theranotes.css` 的 `.tn-delete`，顏色改用 TheraNotes 的 tokens）/ the design system's delete button animation (`.tn-delete` in `src/lib/design/theranotes.css`, recoloured with TheraNotes tokens) | MIT |

## 隨安裝檔散布的函式庫 / Libraries shipped with the installers

| 元件 / Component | 授權 / License |
| --- | --- |
| [OpenSSL](https://www.openssl.org/) 3（Windows 安裝檔內的 `libcrypto-3-x64.dll`、`libssl-3-x64.dll`，建置時取得，不在版本庫內 / bundled in the Windows installers at build time, not stored in the repository） | Apache-2.0 |
| [SQLCipher](https://www.zetetic.net/sqlcipher/)，© Zetetic LLC（透過 `rusqlite` 的 `bundled-sqlcipher` 編入 / compiled in through `rusqlite`'s `bundled-sqlcipher` feature） | BSD-3-Clause |
| [SQLite](https://www.sqlite.org/) | Public domain |
| [Tauri](https://tauri.app/) | MIT OR Apache-2.0 |
| [Typst](https://typst.app/)（PDF 匯出的排版引擎 / the layout engine behind PDF export） | Apache-2.0 |
| [Noto Sans TC](https://github.com/notofonts/noto-cjk)（內附於程式的 PDF 字型，檔案在 `src-tauri/fonts/` / the PDF font compiled into the app, stored in `src-tauri/fonts/`） | OFL-1.1（全文見 / full text in `src-tauri/fonts/OFL.txt`） |
| [PDF.js](https://mozilla.github.io/pdf.js/)，© Mozilla Foundation（附件的 PDF 預覽 / PDF preview for attachments） | Apache-2.0 |
| PDF.js 內附的替代字型 Foxit fonts / the Foxit substitute fonts shipped with PDF.js，© 2014 PDFium Authors | BSD-3-Clause |
| PDF.js 內附的替代字型 Liberation Sans / the Liberation Sans substitute fonts shipped with PDF.js，© Red Hat, Inc. | GPL-2.0，附字型嵌入例外 / with a font embedding exception |
| PDF.js 內附的 Adobe CMap（中日韓文字對照表 / character maps for Chinese, Japanese and Korean），© 1990-2009 Adobe Systems Incorporated | BSD-3-Clause |
| PDF.js 內附的 JBIG2 解碼器 / the JBIG2 decoder shipped with PDF.js，© PDFium Authors、Mozilla Foundation | BSD-3-Clause、Apache-2.0 |
| PDF.js 內附的 OpenJPEG 解碼器 / the OpenJPEG decoder shipped with PDF.js，© OpenJPEG contributors、Mozilla Foundation | BSD-2-Clause |
| PDF.js 內附的 ICC 色彩描述檔 / the ICC colour profile shipped with PDF.js | CC0-1.0 |
| [Svelte](https://svelte.dev/)、[SvelteKit](https://svelte.dev/docs/kit) | MIT |
| [Tailwind CSS](https://tailwindcss.com/) | MIT |

其餘 Rust 與 npm 相依套件列於 `src-tauri/Cargo.lock` 與 `package-lock.json`，各依其自身的授權條款（MIT、Apache-2.0、BSD 等，皆與 GPL-3.0 相容）。

All other Rust and npm dependencies are listed in `src-tauri/Cargo.lock` and `package-lock.json` and remain under their own licenses (MIT, Apache-2.0, BSD and similar, all compatible with GPL-3.0).

### MIT License (Heroicons, Feather)

```
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### SQLCipher License (BSD-3-Clause)

```
Copyright (c) 2025, ZETETIC LLC
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:
    * Redistributions of source code must retain the above copyright
      notice, this list of conditions and the following disclaimer.
    * Redistributions in binary form must reproduce the above copyright
      notice, this list of conditions and the following disclaimer in the
      documentation and/or other materials provided with the distribution.
    * Neither the name of the ZETETIC LLC nor the
      names of its contributors may be used to endorse or promote products
      derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY ZETETIC LLC ''AS IS'' AND ANY
EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL ZETETIC LLC BE LIABLE FOR ANY
DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND
ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### Apache License 2.0 (OpenSSL, Material Design Icons)

授權全文見 <https://www.apache.org/licenses/LICENSE-2.0>。 / The full license text is available at <https://www.apache.org/licenses/LICENSE-2.0>.
