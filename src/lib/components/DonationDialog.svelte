<script lang="ts">
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { invoke } from '@tauri-apps/api/core';
  import { WebviewWindow } from '@tauri-apps/api/webviewWindow';

  interface Props {
    isOpen?: boolean;
    onClose?: () => void;
  }

  let { isOpen = $bindable(false), onClose }: Props = $props();

  async function handleClose() {
    try {
      // 標記為已顯示過
      await invoke('set_donation_prompt_shown');
      isOpen = false;
      onClose?.();
    } catch (error) {
      console.error('設定贊助提示狀態失敗:', error);
      // 即使失敗也關閉對話框
      isOpen = false;
      onClose?.();
    }
  }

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
      alert('無法開啟貢獻者連結，請手動訪問：https://theranotes.net/Contributor/Contributor');
    }
  }
</script>

{#if isOpen}
  <div
    class="fixed inset-0 bg-black bg-opacity-50 z-50 flex items-center justify-center p-4"
    onclick={handleClose}
  >
    <div
      class="bg-cream-50 rounded-xl shadow-2xl max-w-md w-full border border-warm-gray-300"
      onclick={(e) => e.stopPropagation()}
    >
      <div class="p-8">
        <!-- Heart Icon -->
        <div class="flex justify-center mb-6">
          <div
            class="w-20 h-20 bg-gradient-to-br from-brand-primary to-pink-500 rounded-full flex items-center justify-center animate-pulse"
          >
            <svg class="w-12 h-12 text-white" fill="currentColor" viewBox="0 0 24 24">
              <path
                d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z"
              />
            </svg>
          </div>
        </div>

        <!-- Title -->
        <h2 class="text-2xl font-bold text-warm-gray-900 mb-4 text-center">還喜歡TheraNotes嗎？</h2>

        <!-- Content -->
        <div class="space-y-4 text-sm text-warm-gray-700 leading-relaxed mb-6">
          <p class="text-center">希望TheraNotes有為您提供了幫助</p>
          <p class="text-center">TheraNotes是由僅僅一人所開發的免費程式</p>
          <p class="text-center font-medium text-brand-primary">
            如果您願意，請考慮贊助開發者<br />讓TheraNotes能持續維持更新<br
            />每個偉大贊助者的名稱都會加入至貢獻者頁面當中 :D
          </p>
        </div>

        <!-- Buttons -->
        <div class="space-y-3">
          <button
            onclick={openSponsorLink}
            class="w-full px-6 py-3 bg-brand-primary hover:bg-brand-primary-dark text-white font-medium rounded-lg transition-all duration-200 shadow-md hover:shadow-lg hover:scale-105 flex items-center justify-center gap-2"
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
            class="w-full px-6 py-3 bg-gradient-to-r from-yellow-400 via-yellow-500 to-yellow-600 hover:from-yellow-500 hover:via-yellow-600 hover:to-yellow-700 text-white font-medium rounded-lg transition-all duration-200 shadow-md hover:shadow-lg hover:scale-105 flex items-center justify-center gap-2 animate-shimmer bg-[length:200%_100%]"
            style="background-image: linear-gradient(90deg, #fbbf24 0%, #f59e0b 25%, #d97706 50%, #f59e0b 75%, #fbbf24 100%);"
          >
            <svg class="w-5 h-5" fill="currentColor" viewBox="0 0 24 24">
              <path
                d="M12 2L15.09 8.26L22 9.27L17 14.14L18.18 21.02L12 17.77L5.82 21.02L7 14.14L2 9.27L8.91 8.26L12 2Z"
              />
            </svg>
            TheraNotes的貢獻者
          </button>

          <button
            onclick={handleClose}
            class="w-full px-6 py-3 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 font-medium rounded-lg transition-colors duration-200"
          >
            關閉
          </button>
        </div>

        <!-- Note -->
        <p class="text-xs text-warm-gray-500 text-center mt-4">此訊息只會顯示一次</p>
      </div>
    </div>
  </div>
{/if}
