<script lang="ts">
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { WebviewWindow } from '@tauri-apps/api/webviewWindow';

  // 版本號由 release-please 更新（靠這一行結尾的標記找到它），請不要手動修改，
  // 也不要把標記移到別行。
  const APP_VERSION = '2.0.0-alpha.2'; // x-release-please-version

  interface Props {
    isOpen: boolean;
  }

  let { isOpen = $bindable(false) }: Props = $props();

  async function openSponsorLink(event: MouseEvent) {
    event.preventDefault();
    try {
      await openUrl('https://portaly.cc/TheraNotes/support');
    } catch (error) {
      console.error('無法開啟贊助連結:', error);
      alert('無法開啟贊助連結，請手動訪問：https://portaly.cc/TheraNotes/support');
    }
  }

  async function openContributorsLink(event: MouseEvent) {
    event.preventDefault();
    try {
      // 檢查視窗是否已存在，如果存在則聚焦
      const existingWindow = await WebviewWindow.getByLabel('contributors');
      if (existingWindow) {
        await existingWindow.setFocus();
        console.log('貢獻者視窗已存在，已聚焦');
        return;
      }

      // 創建一個新的 WebView 視窗來顯示貢獻者頁面
      const webview = new WebviewWindow('contributors', {
        url: 'https://theranotes.net/Contributor/Contributor',
        title: 'TheraNotes 貢獻者宇宙',
        width: 1000,
        height: 700,
        center: true,
        resizable: true,
        maximizable: true,
        minimizable: true,
        decorations: true,
        transparent: false
      });

      // 監聽視窗創建完成事件
      webview.once('tauri://created', function () {
        console.log('貢獻者視窗已成功開啟');
      });

      // 監聽視窗創建錯誤事件
      webview.once('tauri://error', function (e) {
        console.error('視窗創建錯誤詳情:', JSON.stringify(e, null, 2));
        alert('無法開啟貢獻者視窗，請手動訪問：https://theranotes.net/Contributor/Contributor');
      });
    } catch (error) {
      console.error('無法開啟貢獻者連結，錯誤詳情:', error);
      console.error('錯誤類型:', typeof error);
      console.error('錯誤內容:', JSON.stringify(error, Object.getOwnPropertyNames(error)));
      alert('無法開啟貢獻者連結，請手動訪問：https://theranotes.net/Contributor/Contributor');
    }
  }
</script>

{#if isOpen}
  <div
    class="fixed inset-0 bg-black bg-opacity-50 z-50 flex items-center justify-center p-4"
    onclick={() => (isOpen = false)}
  >
    <div
      class="bg-cream-50 rounded-xl shadow-2xl max-w-3xl w-full max-h-[90vh] overflow-y-auto border border-warm-gray-300"
      onclick={(e) => e.stopPropagation()}
    >
      <div class="p-8">
        <!-- Header -->
        <div class="flex flex-col items-center text-center mb-6">
          <img src="/logo.png" alt="TheraNotes" class="w-20 h-20 mb-4 drop-shadow-lg" />
          <h2 class="text-3xl font-bold text-warm-gray-900 mb-2">TheraNotes</h2>
          <p class="text-sm text-warm-gray-600 mb-2">心理諮商個案管理系統</p>
          <p class="text-xs text-warm-gray-500">版本 {APP_VERSION} | GPL-3.0-or-later</p>
        </div>

        <!-- 開發故事 -->
        <div class="bg-cream-100 p-6 rounded-lg mb-6">
          <h3 class="text-xl font-bold text-warm-gray-900 mb-4 flex items-center gap-2">
            <svg
              class="w-6 h-6 text-brand-primary"
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
            >
              <path
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="2"
                d="M11.049 2.927c.3-.921 1.603-.921 1.902 0l1.519 4.674a1 1 0 00.95.69h4.915c.969 0 1.371 1.24.588 1.81l-3.976 2.888a1 1 0 00-.363 1.118l1.518 4.674c.3.922-.755 1.688-1.538 1.118l-3.976-2.888a1 1 0 00-1.176 0l-3.976 2.888c-.783.57-1.838-.197-1.538-1.118l1.518-4.674a1 1 0 00-.363-1.118l-3.976-2.888c-.784-.57-.38-1.81.588-1.81h4.914a1 1 0 00.951-.69l1.519-4.674z"
              ></path>
            </svg>
            開發 TheraNotes 的初衷
          </h3>
          <div class="space-y-3 text-sm text-warm-gray-700 leading-relaxed">
            <p>嗨，我是開發 TheraNotes 的製作者 Ori_Lee，</p>

            <p>我現在是一名碩三實習中的諮商心理師，也就是剛踏上助人之路沒多久的助人新手。</p>

            <p>
              學習成為一位專業助人者的路途中是充滿困難的，除了行政上面的學習很繁重以外，在專業上的學習更是需要投注大量的心力去精進自己的能力。
            </p>

            <p>
              在我實習以來，手上的個案數量日漸增多，我跟身邊的同儕也開始遇到一個狀況，那就是當案量提升時，我們的大腦已經無法隨時在每個晤談開始時都記得每個特別的案主的狀況了。
            </p>

            <p>
              在這樣的狀況下對於我們個人而言是一種認知的耗竭、對於案主而言是損害到他接受有效晤談的權益、對學習而言也是進入到一種原地踏步的無效能感，所以我想要試圖改善這個情況。
            </p>

            <p>
              一開始我嘗試用 Google Sheets
              來記錄我的晤談反思和督導的建議，但很快我意識到，將重要的晤談反思儲存在雲端空間實在冒著過大的資安風險，所以我轉而改用本機的
              Excel 來儲存我的晤談資料。
            </p>

            <p>
              但是時間久了，我發現 Excel
              並不適合用來儲存每段文字都可能很長的晤談反思，時間久了要去查閱每位個案的狀態實在是一件勞心費神的事情。
            </p>

            <p class="font-semibold text-brand-primary">
              於是！！就有了 TheraNotes
              的誕生，這個系統從發想到實行到發布都是我一個人包辦，耗費了好多好多的休假時間 QQ
            </p>

            <p>
              不過我真的很想從一個使用者的視角，為所有助人的學習者（當然也包含我自己）提供一些助力，因此我開始發想藍圖、確定功能、摸索系統框架，最後製作出了這個個人版本的個案管理系統，這個系統的主要目的在於讓所有專業助人者們可以記錄下一些晤談中重要的札記，以提升諮商的效能和個人的專業成長，真心希望這個系統能夠幫助到所有現在看到這段文字的你。
            </p>

            <p>
              謝謝你讀到這邊，我知道如果你跟我一樣是諮商實習生，大概現在經濟都蠻困難的，所以
              TheraNotes
              整個系統都是不需要付費的，不過如果你覺得這個系統有幫助到你，也可以藉由下方的連結請我喝杯咖啡或吃頓晚餐，這是非強制的，所以請隨喜
              :D
            </p>

            <div class="mt-4 text-right">
              <p class="font-medium">TheraNotes 製作者</p>
              <p class="font-semibold text-brand-primary">Ori_Lee 敬上</p>
              <p class="text-xs text-warm-gray-500">2025.10.6</p>
            </div>
          </div>
        </div>

        <!-- 主要功能 -->
        <div class="bg-cream-100 p-4 rounded-lg mb-6">
          <h3 class="font-semibold text-warm-gray-900 mb-3">主要功能</h3>
          <ul class="text-sm text-warm-gray-700 space-y-1 grid grid-cols-2 gap-2">
            <li>• 個案資料管理</li>
            <li>• 諮商紀錄撰寫</li>
            <li>• 快速存檔與自動儲存</li>
            <li>• 畫面縮放功能</li>
            <li>• 鍵盤快捷鍵支援</li>
            <li>• 本機儲存保護隱私</li>
          </ul>
        </div>

        <!-- 贊助按鈕 -->
        <div
          class="bg-gradient-to-r from-brand-secondary to-cream-100 p-6 rounded-lg mb-6 text-center"
        >
          <h3 class="font-semibold text-warm-gray-900 mb-3 flex items-center justify-center gap-2">
            <svg class="w-5 h-5 text-brand-primary" fill="currentColor" viewBox="0 0 24 24">
              <path
                d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z"
              />
            </svg>
            支持 TheraNotes 持續開發
          </h3>
          <p class="text-sm text-warm-gray-700 mb-4">
            如果這個系統有幫助到你，請贊助支持TheraNotes持續開發！<br
            />每個偉大贊助者的名稱都會加入至貢獻者頁面當中 :D
          </p>
          <button
            onclick={openSponsorLink}
            class="inline-flex items-center gap-2 px-8 py-3 bg-brand-primary hover:bg-brand-primary-dark text-white font-medium rounded-lg transition-all duration-200 shadow-md hover:shadow-lg hover:scale-105"
          >
            <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="2"
                d="M4.318 6.318a4.5 4.5 0 000 6.364L12 20.364l7.682-7.682a4.5 4.5 0 00-6.364-6.364L12 7.636l-1.318-1.318a4.5 4.5 0 00-6.364 0z"
              ></path>
            </svg>
            贊助支持
          </button>

          <button
            onclick={openContributorsLink}
            class="inline-flex items-center gap-2 px-8 py-3 bg-gradient-to-r from-yellow-400 via-yellow-500 to-yellow-600 hover:from-yellow-500 hover:via-yellow-600 hover:to-yellow-700 text-white font-medium rounded-lg transition-all duration-200 shadow-md hover:shadow-lg hover:scale-105 animate-shimmer bg-[length:200%_100%]"
            style="background-image: linear-gradient(90deg, #fbbf24 0%, #f59e0b 25%, #d97706 50%, #f59e0b 75%, #fbbf24 100%);"
          >
            <svg class="w-5 h-5" fill="currentColor" viewBox="0 0 24 24">
              <path
                d="M12 2L15.09 8.26L22 9.27L17 14.14L18.18 21.02L12 17.77L5.82 21.02L7 14.14L2 9.27L8.91 8.26L12 2Z"
              />
            </svg>
            TheraNotes的貢獻者
          </button>
        </div>

        <!-- 關閉按鈕 -->
        <button
          onclick={() => (isOpen = false)}
          class="w-full px-6 py-3 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 font-medium rounded-lg transition-colors duration-200"
        >
          關閉
        </button>
      </div>
    </div>
  </div>
{/if}
