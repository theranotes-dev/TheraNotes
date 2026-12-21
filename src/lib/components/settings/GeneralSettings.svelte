<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';

  let { isFirstRun = false } = $props();

  let currentDbPath = $state('');
  let defaultDbPaths = $state<string[]>([]);
  let selectedPath = $state('');
  let moveExisting = $state(true);
  let loading = $state(false);
  let message = $state<{ type: 'success' | 'error'; text: string } | null>(null);

  onMount(async () => {
    await loadPaths();
  });

  async function loadPaths() {
    try {
      currentDbPath = await invoke<string>('get_current_db_dir');
      defaultDbPaths = await invoke<string[]>('get_default_db_dirs');
      selectedPath = currentDbPath;
    } catch (error) {
      console.error('載入路徑失敗:', error);
      showMessage('error', '載入設定失敗');
    }
  }

  async function selectCustomPath() {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        defaultPath: currentDbPath
      });

      if (selected && typeof selected === 'string') {
        selectedPath = selected;
      }
    } catch (error) {
      console.error('選擇路徑失敗:', error);
      showMessage('error', '選擇路徑失敗');
    }
  }

  async function applySettings() {
    loading = true;
    message = null;

    try {
      if (!isFirstRun && selectedPath === currentDbPath) {
        showMessage('error', '路徑未改變');
        return;
      }

      // 設定資料夾路徑（不管是預設還是自訂）
      await invoke('set_custom_db_dir', {
        newDir: selectedPath,
        moveExisting: moveExisting
      });

      showMessage(
        'success',
        isFirstRun ? '設定完成！' : '路徑已更新，請重新啟動應用程式以套用變更'
      );

      await loadPaths();
    } catch (error) {
      console.error('設定失敗:', error);
      showMessage('error', `設定失敗: ${error}`);
    } finally {
      loading = false;
    }
  }

  async function resetToDefault() {
    loading = true;
    message = null;

    try {
      await invoke('reset_to_default_path');
      await loadPaths();
      selectedPath = currentDbPath;
      showMessage('success', '已重設為預設路徑，請重新登入以套用變更');
    } catch (error) {
      console.error('重設失敗:', error);
      showMessage('error', `重設失敗: ${error}`);
    } finally {
      loading = false;
    }
  }

  function showMessage(type: 'success' | 'error', text: string) {
    message = { type, text };
    setTimeout(() => {
      message = null;
    }, 5000);
  }
</script>

<div class="space-y-6">
  <!-- 訊息提示 -->
  {#if message}
    <div
      class="p-4 rounded-lg {message.type === 'success'
        ? 'bg-green-100 text-green-800'
        : 'bg-red-100 text-red-800'}"
    >
      {message.text}
    </div>
  {/if}

  <!-- 資料庫路徑設定 -->
  <div class="bg-cream-100 p-6 rounded-lg">
    <h3 class="text-lg font-semibold text-warm-gray-900 mb-4">資料庫儲存資料夾</h3>

    <!-- 當前路徑 -->
    <div class="mb-4">
      <label class="block text-sm font-medium text-warm-gray-700 mb-2">目前使用的資料夾</label>
      <div
        class="p-3 bg-cream-50 rounded border border-warm-gray-300 text-sm text-warm-gray-800 break-all"
      >
        {currentDbPath}
      </div>
    </div>

    <!-- 預設路徑選項 -->
    <div class="mb-4">
      <label class="block text-sm font-medium text-warm-gray-700 mb-2">選擇資料夾</label>
      <div class="space-y-2">
        {#each defaultDbPaths as path}
          <label
            class="flex items-center p-3 bg-cream-50 rounded border border-warm-gray-300 hover:bg-cream-100 cursor-pointer transition-colors"
          >
            <input type="radio" name="dbPath" value={path} bind:group={selectedPath} class="mr-3" />
            <span class="text-sm text-warm-gray-800 break-all flex-1">{path}</span>
            {#if path.includes('P:\\')}
              <span class="ml-2 px-2 py-1 bg-blue-100 text-blue-800 text-xs rounded">P槽</span>
            {:else if path.includes('AppData')}
              <span class="ml-2 px-2 py-1 bg-green-100 text-green-800 text-xs rounded">本機</span>
            {/if}
          </label>
        {/each}

        <!-- 自訂資料夾 -->
        <div class="flex gap-2">
          <input
            type="text"
            bind:value={selectedPath}
            placeholder="或輸入自訂資料夾路徑"
            class="flex-1 px-3 py-2 border border-warm-gray-300 rounded-lg focus:outline-none focus:ring-2 focus:ring-brand-primary text-sm"
          />
          <button
            onclick={selectCustomPath}
            class="px-4 py-2 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 rounded-lg transition-colors text-sm font-medium"
          >
            瀏覽資料夾...
          </button>
        </div>
      </div>
    </div>

    <!-- 遷移選項 -->
    <label class="flex items-center mb-4 p-3 bg-yellow-50 rounded border border-yellow-200">
      <input type="checkbox" bind:checked={moveExisting} class="mr-3" />
      <div class="flex-1">
        <span class="text-sm font-medium text-warm-gray-800">複製現有資料庫到新位置</span>
        <p class="text-xs text-warm-gray-600 mt-1">建議勾選，以保留現有資料</p>
      </div>
    </label>

    <!-- 說明 -->
    <div class="bg-blue-50 p-4 rounded border border-blue-200 text-sm text-warm-gray-700 mb-4">
      <p class="font-medium mb-2">📌 說明：</p>
      <ul class="space-y-1 text-xs">
        {#if isFirstRun}
          <li>• 預設使用本機 AppData 資料夾儲存資料庫</li>
          <li>• 您可以選擇 P槽 或其他自訂位置</li>
          <li>• 首次使用建議直接使用預設位置</li>
        {:else}
          <li>• 預設使用本機 AppData 資料夾</li>
          <li>• 變更路徑後需要重新登入才會生效</li>
          <li>• 建議勾選「複製現有資料庫」以避免資料遺失</li>
        {/if}
        <li>• 資料庫檔案 (TheraNotes.tndb) 會自動建立在選擇的資料夾中</li>
      </ul>
    </div>

    <!-- 按鈕 -->
    <div class="flex gap-3">
      <button
        onclick={applySettings}
        disabled={loading || (!isFirstRun && selectedPath === currentDbPath)}
        class="flex-1 px-6 py-3 bg-brand-primary hover:bg-brand-primary-dark text-white font-medium rounded-lg transition-colors duration-200 disabled:opacity-50 disabled:cursor-not-allowed"
      >
        {#if loading}
          處理中...
        {:else if isFirstRun}
          確認並繼續
        {:else}
          套用設定
        {/if}
      </button>
      {#if !isFirstRun}
        <button
          onclick={resetToDefault}
          disabled={loading}
          class="px-6 py-3 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 font-medium rounded-lg transition-colors duration-200 disabled:opacity-50 disabled:cursor-not-allowed"
        >
          重設預設
        </button>
      {/if}
    </div>
  </div>
</div>
