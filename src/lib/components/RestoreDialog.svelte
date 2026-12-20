<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';

  let { isOpen = $bindable(false) } = $props();

  let selectedDbFile = $state('');
  let confirmRestore = $state(false);
  let loading = $state(false);
  let message = $state<{ type: 'success' | 'error'; text: string } | null>(null);
  const backupFileInputId = `restore-db-file-${Math.random().toString(36).slice(2)}`;
  const dialogTitleId = `restore-dialog-title-${Math.random().toString(36).slice(2)}`;

  function handleOverlayKey(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      closeDialog();
      return;
    }

    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      closeDialog();
    }
  }

  async function selectDbFile() {
    try {
      const selected = await open({
        multiple: false,
        title: '選擇備份的資料庫檔案',
        filters: [
          {
            name: 'Database',
            extensions: ['tndb', 'db']
          }
        ]
      });

      if (selected && typeof selected === 'string') {
        selectedDbFile = selected;
      }
    } catch (error) {
      console.error('選擇資料庫檔案失敗:', error);
      showMessage('error', '選擇檔案失敗');
    }
  }

  async function executeRestore() {
    if (!selectedDbFile) {
      showMessage('error', '請先選擇備份的資料庫檔案');
      return;
    }

    if (!confirmRestore) {
      showMessage('error', '請確認您了解還原會覆蓋當前資料');
      return;
    }

    loading = true;
    message = null;

    try {
      await invoke('restore_database', {
        backupDbPath: selectedDbFile,
        backupJsonPath: null
      });

      showMessage('success', '還原成功！請重新登入以使用還原的資料庫');

      // 成功後延遲關閉並重新整理
      setTimeout(() => {
        window.location.reload();
      }, 2000);
    } catch (error) {
      console.error('還原失敗:', error);
      showMessage('error', `還原失敗: ${error}`);
      loading = false;
    }
  }

  function showMessage(type: 'success' | 'error', text: string) {
    message = { type, text };
  }

  function closeDialog() {
    isOpen = false;
    selectedDbFile = '';
    confirmRestore = false;
    message = null;
  }
</script>

{#if isOpen}
  <div
    class="fixed inset-0 bg-black bg-opacity-50 z-50 flex items-center justify-center p-4"
    role="button"
    tabindex="0"
    onclick={(event) => {
      if (event.target === event.currentTarget) {
        closeDialog();
      }
    }}
    onkeydown={handleOverlayKey}
  >
    <div
      class="bg-cream-50 rounded-xl shadow-2xl max-w-2xl w-full border border-warm-gray-300"
      role="dialog"
      aria-modal="true"
      aria-labelledby={dialogTitleId}
      tabindex="-1"
    >
      <div class="p-8">
        <!-- Header -->
        <div class="flex items-center justify-between mb-6">
          <h2
            id={dialogTitleId}
            class="text-2xl font-bold text-warm-gray-900 flex items-center gap-2"
          >
            <svg
              class="w-6 h-6 text-orange-600"
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
            >
              <path
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="2"
                d="M4 16v1a3 3 0 003 3h10a3 3 0 003-3v-1m-4-8l-4-4m0 0L8 8m4-4v12"
              ></path>
            </svg>
            還原資料庫
          </h2>
          <button
            onclick={closeDialog}
            class="text-warm-gray-500 hover:text-warm-gray-700"
            title="關閉"
            aria-label="關閉對話框"
          >
            <svg class="w-6 h-6" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="2"
                d="M6 18L18 6M6 6l12 12"
              ></path>
            </svg>
          </button>
        </div>

        <!-- 訊息提示 -->
        {#if message}
          <div
            class="mb-4 p-4 rounded-lg {message.type === 'success'
              ? 'bg-green-100 text-green-800'
              : 'bg-red-100 text-red-800'}"
          >
            {message.text}
          </div>
        {/if}

        <!-- 警告 -->
        <div class="bg-red-50 p-4 rounded-lg border-2 border-red-300 mb-6">
          <div class="flex items-start gap-3">
            <svg
              class="w-6 h-6 text-red-600 flex-shrink-0 mt-0.5"
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
            >
              <path
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="2"
                d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z"
              ></path>
            </svg>
            <div>
              <p class="font-bold text-red-900 mb-2">⚠️ 重要警告</p>
              <ul class="text-sm text-red-800 space-y-1">
                <li>• 還原將會<strong>覆蓋當前的資料庫</strong></li>
                <li>• 當前資料庫會自動備份為 <code>.tndb.old</code> 檔案</li>
                <li>• 還原完成後需要<strong>重新登入</strong></li>
                <li>• 請確保備份檔案來源可靠</li>
              </ul>
            </div>
          </div>
        </div>

        <!-- 選擇備份檔案 -->
        <div class="space-y-4 mb-6">
          <!-- 資料庫檔案（必選） -->
          <div>
            <label
              class="block text-sm font-medium text-warm-gray-700 mb-2"
              for={backupFileInputId}
            >
              備份的資料庫檔案 <span class="text-red-600">*</span>
            </label>
            <div class="flex gap-2">
              <input
                type="text"
                id={backupFileInputId}
                bind:value={selectedDbFile}
                placeholder="請選擇 .tndb 或 .db 檔案"
                readonly
                class="flex-1 px-4 py-2 border border-warm-gray-300 rounded-lg bg-cream-100 text-warm-gray-800"
              />
              <button
                onclick={selectDbFile}
                disabled={loading}
                class="px-4 py-2 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 rounded-lg transition-colors font-medium disabled:opacity-50"
              >
                瀏覽...
              </button>
            </div>
          </div>
        </div>

        <!-- 確認勾選 -->
        <label
          class="flex items-start gap-3 p-4 bg-yellow-50 rounded-lg border border-yellow-300 mb-6 cursor-pointer"
        >
          <input type="checkbox" bind:checked={confirmRestore} disabled={loading} class="mt-1" />
          <span class="text-sm text-warm-gray-800">
            我了解還原會覆蓋當前資料庫，且已確認備份檔案來源可靠
          </span>
        </label>

        <!-- 按鈕 -->
        <div class="flex gap-3">
          <button
            onclick={executeRestore}
            disabled={loading || !selectedDbFile || !confirmRestore}
            class="flex-1 px-6 py-3 bg-orange-600 hover:bg-orange-700 text-white font-medium rounded-lg transition-colors duration-200 disabled:opacity-50 disabled:cursor-not-allowed"
          >
            {loading ? '還原中...' : '確認還原'}
          </button>
          <button
            onclick={closeDialog}
            disabled={loading}
            class="px-6 py-3 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 font-medium rounded-lg transition-colors duration-200 disabled:opacity-50"
          >
            取消
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}
