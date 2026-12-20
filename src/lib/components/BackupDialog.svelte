<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';

  let { isOpen = $bindable(false) } = $props();

  let selectedBackupDir = $state('');
  let loading = $state(false);
  let message = $state<{ type: 'success' | 'error'; text: string; files?: string[] } | null>(null);

  // 載入預設備份路徑
  onMount(async () => {
    try {
      const currentDbDir = await invoke<string>('get_current_db_dir');
      selectedBackupDir = currentDbDir;
    } catch (error) {
      console.error('載入預設備份路徑失敗:', error);
    }
  });

  async function selectBackupDir() {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: '選擇備份資料夾'
      });

      if (selected && typeof selected === 'string') {
        selectedBackupDir = selected;
      }
    } catch (error) {
      console.error('選擇備份資料夾失敗:', error);
      showMessage('error', '選擇資料夾失敗');
    }
  }

  async function executeBackup() {
    if (!selectedBackupDir) {
      showMessage('error', '請先選擇備份資料夾');
      return;
    }

    loading = true;
    message = null;

    try {
      const backedUpFiles = await invoke<string[]>('backup_database', {
        backupDir: selectedBackupDir
      });

      showMessage('success', `備份成功！已備份 ${backedUpFiles.length} 個檔案`, backedUpFiles);

      // 成功後延遲關閉對話框
      setTimeout(() => {
        isOpen = false;
        selectedBackupDir = '';
        message = null;
      }, 3000);
    } catch (error) {
      console.error('備份失敗:', error);
      showMessage('error', `備份失敗: ${error}`);
    } finally {
      loading = false;
    }
  }

  // 匯出為 .db：給其他 SQLCipher 工具開啟用，密碼不變
  async function exportAsDb() {
    try {
      const dest = await save({
        title: '匯出為 .db',
        defaultPath: 'TheraNotes_export.db',
        filters: [{ name: 'Database', extensions: ['db'] }]
      });
      if (!dest) return;

      loading = true;
      message = null;
      const exported = await invoke<string>('export_database_as_db', { destPath: dest });
      showMessage('success', '已匯出為 .db', [exported]);
    } catch (error) {
      console.error('匯出失敗:', error);
      showMessage('error', `${error}`);
    } finally {
      loading = false;
    }
  }

  function showMessage(type: 'success' | 'error', text: string, files?: string[]) {
    message = { type, text, files };
  }

  function closeDialog() {
    isOpen = false;
    selectedBackupDir = '';
    message = null;
  }
</script>

{#if isOpen}
  <div
    class="fixed inset-0 bg-black bg-opacity-50 z-50 flex items-center justify-center p-4"
    onclick={closeDialog}
  >
    <div
      class="bg-cream-50 rounded-xl shadow-2xl max-w-2xl w-full border border-warm-gray-300"
      onclick={(e) => e.stopPropagation()}
    >
      <div class="p-8">
        <!-- Header -->
        <div class="flex items-center justify-between mb-6">
          <h2 class="text-2xl font-bold text-warm-gray-900 flex items-center gap-2">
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
                d="M8 7H5a2 2 0 00-2 2v9a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-3m-1 4l-3 3m0 0l-3-3m3 3V4"
              ></path>
            </svg>
            備份資料庫
          </h2>
          <button
            onclick={closeDialog}
            class="text-warm-gray-500 hover:text-warm-gray-700"
            title="關閉"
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
            <p class="font-medium">{message.text}</p>
            {#if message.files && message.files.length > 0}
              <div class="mt-2 text-sm">
                <p class="font-semibold mb-1">檔案：</p>
                <ul class="space-y-1">
                  {#each message.files as file}
                    <li class="break-all">• {file}</li>
                  {/each}
                </ul>
              </div>
            {/if}
          </div>
        {/if}

        <!-- 說明 -->
        <div class="bg-blue-50 p-4 rounded-lg border border-blue-200 mb-6">
          <p class="text-sm text-warm-gray-700 mb-2">
            <span class="font-semibold">📌 備份說明：</span>
          </p>
          <ul class="text-xs text-warm-gray-700 space-y-1">
            <li>• 將備份資料庫檔案 (TheraNotes.tndb)</li>
            <li>• 備份檔案會儲存在所選路徑下的 <strong>backups</strong> 子資料夾中</li>
            <li>• 備份檔案會加上時間戳記，不會覆蓋舊的備份</li>
            <li>• 預設備份到與資料庫相同的位置，您也可以選擇其他安全位置</li>
          </ul>
        </div>

        <!-- 選擇備份資料夾 -->
        <div class="mb-6">
          <label class="block text-sm font-medium text-warm-gray-700 mb-2">備份資料夾</label>
          <div class="flex gap-2">
            <input
              type="text"
              bind:value={selectedBackupDir}
              placeholder="請選擇備份資料夾"
              readonly
              class="flex-1 px-4 py-2 border border-warm-gray-300 rounded-lg bg-cream-100 text-warm-gray-800"
            />
            <button
              onclick={selectBackupDir}
              disabled={loading}
              class="px-4 py-2 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 rounded-lg transition-colors font-medium disabled:opacity-50"
            >
              瀏覽...
            </button>
          </div>
        </div>

        <!-- 按鈕 -->
        <div class="flex gap-3">
          <button
            onclick={executeBackup}
            disabled={loading || !selectedBackupDir}
            class="flex-1 px-6 py-3 bg-brand-primary hover:bg-brand-primary-dark text-white font-medium rounded-lg transition-colors duration-200 disabled:opacity-50 disabled:cursor-not-allowed"
          >
            {loading ? '備份中...' : '開始備份'}
          </button>
          <button
            onclick={closeDialog}
            disabled={loading}
            class="px-6 py-3 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 font-medium rounded-lg transition-colors duration-200 disabled:opacity-50"
          >
            取消
          </button>
        </div>

        <!-- 匯出為 .db -->
        <div
          class="mt-6 pt-4 border-t border-warm-gray-200 flex items-center justify-between gap-4"
        >
          <p class="text-xs text-warm-gray-600">
            若需以其他 SQLCipher 工具開啟資料庫，可匯出為 .db。密碼不變，匯出的檔案不含還原資料。
          </p>
          <button
            onclick={exportAsDb}
            disabled={loading}
            class="shrink-0 px-4 py-2 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 text-sm font-medium rounded-lg transition-colors duration-200 disabled:opacity-50"
          >
            匯出為 .db
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}
