<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { isAuthenticated } from '#lib/stores/authStore.ts';
  import { onMount } from 'svelte';
  import Settings from '#lib/components/Settings.svelte';
  import FirstTimeSetup from '#lib/components/FirstTimeSetup.svelte';
  import UpgradeConfirmDialog from '#lib/components/UpgradeConfirmDialog.svelte';

  let password = $state('');
  let errorMessage = $state('');
  let isLoading = $state(false);
  let showSettings = $state(false);
  let isFirstRun = $state(false);
  let showFirstTimeSetup = $state(false);
  let showDbNotFoundDialog = $state(false);
  let tempPassword = $state(''); // 暫存密碼,用於創建新資料庫
  let showUpgradeDialog = $state(false);

  onMount(async () => {
    try {
      const firstRun = await invoke<boolean>('is_first_run');
      isFirstRun = firstRun;
      if (firstRun) {
        showFirstTimeSetup = true;
      }
    } catch (error) {
      console.error('檢查首次啟動失敗:', error);
    }
  });

  async function handleUnlock(e: Event) {
    e.preventDefault();

    if (!password) {
      errorMessage = '請輸入密碼。';
      return;
    }
    isLoading = true;
    errorMessage = '';

    try {
      await invoke('unlock_database', { password: password });
      isAuthenticated.set(true);
    } catch (error) {
      const errorStr = String(error);
      if (errorStr.includes('DB_FILE_NOT_FOUND')) {
        // 資料庫檔案不存在
        tempPassword = password;
        showDbNotFoundDialog = true;
        isLoading = false;
      } else if (errorStr.includes('UPGRADE_CONFIRMATION_REQUIRED')) {
        // 密碼正確，但資料庫需要升級：先詢問
        showUpgradeDialog = true;
        isLoading = false;
      } else {
        errorMessage = `${error}`;
        isLoading = false;
      }
    }
  }

  async function handleCreateNewDb() {
    isLoading = true;
    showDbNotFoundDialog = false;

    try {
      // 使用暫存的密碼創建新資料庫
      await invoke('unlock_database', {
        password: tempPassword,
        createIfNotExists: true
      });
      isAuthenticated.set(true);
    } catch (error) {
      errorMessage = `${error}`;
      isLoading = false;
    }
  }

  async function handleConfirmUpgrade() {
    isLoading = true;
    try {
      await invoke('unlock_database', { password: password, confirmUpgrade: true });
      showUpgradeDialog = false;
      isAuthenticated.set(true);
    } catch (error) {
      showUpgradeDialog = false;
      errorMessage = `${error}`;
      isLoading = false;
    }
  }

  function handleCancelUpgrade() {
    showUpgradeDialog = false;
    password = '';
  }

  function handleChoosePath() {
    showDbNotFoundDialog = false;
    showSettings = true;
  }

  function handleCancelDialog() {
    showDbNotFoundDialog = false;
    tempPassword = '';
    password = '';
  }

  function openSettings() {
    showSettings = true;
  }

  function handleSetupComplete() {
    showFirstTimeSetup = false;
    isAuthenticated.set(true);
  }
</script>

<div class="flex min-h-screen items-center justify-center bg-cream-100 px-4">
  <div
    class="w-full max-w-sm space-y-6 rounded-2xl bg-cream-50 p-8 shadow-xl border border-warm-gray-200"
  >
    <div class="text-center space-y-4">
      <!-- Logo Icon -->
      <div class="flex justify-center">
        <img src="/logo.png" alt="TheraNotes Logo" class="w-24 h-24 drop-shadow-lg" />
      </div>
      <div>
        <h2 class="text-3xl font-bold text-warm-gray-900">TheraNotes</h2>
        <p class="mt-2 text-sm text-warm-gray-600">請輸入密碼解鎖</p>
      </div>
    </div>

    <form class="space-y-6" onsubmit={handleUnlock}>
      <div>
        <label for="password-input" class="sr-only">Password</label>
        <input
          id="password-input"
          type="password"
          bind:value={password}
          placeholder="Password"
          disabled={isLoading}
          class="block w-full rounded-lg border-warm-gray-300 px-4 py-3 shadow-sm focus:border-brand-primary bg-cream-200 text-warm-gray-900 placeholder-warm-gray-400 focus:ring-2 focus:ring-brand-primary transition"
        />
      </div>

      <div>
        <button
          type="submit"
          disabled={isLoading}
          class="flex w-full justify-center rounded-lg border border-transparent bg-brand-primary px-4 py-3 text-sm font-semibold text-white shadow-md transition hover:bg-brand-coral-light hover:shadow-lg disabled:cursor-not-allowed disabled:opacity-50"
        >
          {#if isLoading}
            解鎖中...
          {:else}
            解鎖
          {/if}
        </button>
      </div>
    </form>

    {#if errorMessage}
      <p class="mt-2 text-center text-sm font-semibold text-red-600">
        {errorMessage}
      </p>
    {/if}

    <!-- 資料庫位置設定按鈕 -->
    <div class="text-center">
      <button
        onclick={openSettings}
        class="text-sm text-warm-gray-600 hover:text-brand-primary transition-colors underline"
      >
        變更資料庫儲存位置
      </button>
    </div>
  </div>
</div>

<!-- 資料庫檔案不存在對話框 -->
{#if showDbNotFoundDialog}
  <div class="fixed inset-0 bg-black bg-opacity-50 z-50 flex items-center justify-center p-4">
    <div class="bg-cream-50 rounded-xl shadow-2xl max-w-md w-full border border-warm-gray-300 p-6">
      <div class="text-center mb-6">
        <div
          class="w-16 h-16 bg-yellow-100 rounded-full flex items-center justify-center mx-auto mb-4"
        >
          <svg
            class="w-8 h-8 text-yellow-600"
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
        </div>
        <h3 class="text-xl font-bold text-warm-gray-900 mb-2">找不到資料庫檔案</h3>
        <p class="text-sm text-warm-gray-600">在指定的路徑下沒有找到 TheraNotes.tndb 檔案</p>
      </div>

      <div class="bg-blue-50 p-4 rounded-lg border border-blue-200 mb-6">
        <p class="text-sm text-warm-gray-700 mb-2">
          <span class="font-semibold">您可以選擇：</span>
        </p>
        <ul class="text-xs text-warm-gray-600 space-y-1">
          <li>• <strong>創建新資料庫</strong>：在當前路徑建立一個新的資料庫檔案</li>
          <li>• <strong>重新選擇路徑</strong>：指定其他包含資料庫檔案的路徑</li>
        </ul>
      </div>

      <div class="space-y-3">
        <button
          onclick={handleCreateNewDb}
          disabled={isLoading}
          class="w-full px-4 py-3 bg-brand-primary hover:bg-brand-primary-dark text-white font-semibold rounded-lg transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
        >
          創建新資料庫
        </button>
        <button
          onclick={handleChoosePath}
          disabled={isLoading}
          class="w-full px-4 py-3 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 font-semibold rounded-lg transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
        >
          重新選擇路徑
        </button>
        <button
          onclick={handleCancelDialog}
          disabled={isLoading}
          class="w-full px-4 py-3 bg-white hover:bg-cream-100 text-warm-gray-600 font-medium rounded-lg border border-warm-gray-300 transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
        >
          取消
        </button>
      </div>
    </div>
  </div>
{/if}

<!-- 升級舊版資料庫前的確認 -->
{#if showUpgradeDialog}
  <UpgradeConfirmDialog
    isUpgrading={isLoading}
    onConfirm={handleConfirmUpgrade}
    onCancel={handleCancelUpgrade}
  />
{/if}

<!-- 首次啟動完整流程 -->
{#if showFirstTimeSetup}
  <FirstTimeSetup onComplete={handleSetupComplete} />
{/if}

<!-- 一般設定視窗 -->
<Settings bind:isOpen={showSettings} isFirstRun={false} />
