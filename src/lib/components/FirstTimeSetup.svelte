<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';
  import UpgradeConfirmDialog from '#lib/components/UpgradeConfirmDialog.svelte';

  let { onComplete }: { onComplete: () => void } = $props();

  // 步驟管理
  let currentStep = $state(1); // 1: 歡迎, 2: 路徑設定, 3: 密碼設定
  const totalSteps = 3;

  // 資料庫模式選擇
  let hasExistingDb = $state<boolean | null>(null);

  // 路徑設定
  let currentDbPath = $state('');
  let defaultDbPaths = $state<string[]>([]);
  let selectedPath = $state('');
  let loading = $state(false);
  let message = $state<{ type: 'success' | 'error'; text: string } | null>(null);

  // 密碼設定
  let password = $state('');
  let confirmPassword = $state('');
  let passwordError = $state('');
  let showUpgradeDialog = $state(false);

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
    }
  }

  async function selectCustomPath() {
    try {
      if (hasExistingDb) {
        // 選擇現有的資料庫檔案（.tndb，或 v1.6.x 的 .db）
        const selected = await open({
          directory: false,
          multiple: false,
          defaultPath: currentDbPath,
          filters: [
            {
              name: 'Database',
              extensions: ['tndb', 'db']
            }
          ]
        });

        if (selected && typeof selected === 'string') {
          selectedPath = selected;
        }
      } else {
        // 選擇資料夾
        const selected = await open({
          directory: true,
          multiple: false,
          defaultPath: currentDbPath
        });

        if (selected && typeof selected === 'string') {
          selectedPath = selected;
        }
      }
    } catch (error) {
      console.error('選擇路徑失敗:', error);
      showMessage('error', '選擇路徑失敗');
    }
  }

  async function handlePathSubmit() {
    loading = true;
    message = null;

    try {
      if (hasExistingDb) {
        // 使用現有的資料庫檔案
        await invoke('set_existing_db_path', {
          dbFilePath: selectedPath
        });
      } else {
        // 新建資料庫(選擇資料夾)
        await invoke('set_custom_db_dir', {
          newDir: selectedPath,
          moveExisting: false
        });
      }

      showMessage('success', '路徑設定完成！');

      setTimeout(() => {
        currentStep = 3; // 進入密碼設定
        message = null;
      }, 800);
    } catch (error) {
      console.error('設定失敗:', error);
      showMessage('error', `設定失敗: ${error}`);
    } finally {
      loading = false;
    }
  }

  async function handlePasswordSubmit(confirmUpgrade = false) {
    passwordError = '';

    if (!password) {
      passwordError = '請輸入密碼';
      return;
    }

    // 只有新建資料庫時才需要確認密碼和驗證長度
    if (!hasExistingDb) {
      if (password !== confirmPassword) {
        passwordError = '兩次輸入的密碼不一致';
        return;
      }

      if (password.length < 4) {
        passwordError = '密碼長度至少需要 4 個字元';
        return;
      }
    }

    loading = true;

    try {
      // 使用設定的密碼解鎖資料庫（首次會建立資料庫）
      await invoke('unlock_database', {
        password: password,
        createIfNotExists: !hasExistingDb, // 只有新建資料庫時才允許創建
        confirmUpgrade
      });
      showUpgradeDialog = false;

      showMessage(
        'success',
        hasExistingDb ? '解鎖成功！正在進入系統...' : '設定完成！正在進入系統...'
      );

      setTimeout(() => {
        onComplete();
      }, 1000);
    } catch (error) {
      if (!confirmUpgrade && String(error).includes('UPGRADE_CONFIRMATION_REQUIRED')) {
        // 密碼正確，但選用的是舊版資料庫：先詢問是否升級
        showUpgradeDialog = true;
        return;
      }
      showUpgradeDialog = false;
      console.error(hasExistingDb ? '密碼解鎖失敗:' : '密碼設定失敗:', error);
      passwordError = hasExistingDb ? `密碼錯誤: ${error}` : `設定失敗: ${error}`;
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

  function nextStep() {
    if (currentStep < totalSteps) {
      currentStep++;
    }
  }

  function selectDbMode(mode: boolean) {
    hasExistingDb = mode;
    nextStep();
  }

  function prevStep() {
    if (currentStep > 1) {
      currentStep--;
      message = null;
      passwordError = '';
    }
  }
</script>

<div
  class="fixed inset-0 bg-gradient-to-br from-brand-secondary via-cream-100 to-brand-coral-light z-50 flex items-center justify-center p-4"
>
  <div
    class="bg-cream-50 rounded-xl shadow-2xl max-w-2xl w-full border border-warm-gray-300 overflow-hidden"
  >
    <!-- 進度指示器 -->
    <div class="bg-warm-gray-100 px-8 py-4 border-b border-warm-gray-200">
      <div class="flex items-center justify-between mb-2">
        {#each Array(totalSteps) as _, i}
          <div class="flex items-center {i < totalSteps - 1 ? 'flex-1' : ''}">
            <div
              class="w-8 h-8 rounded-full flex items-center justify-center text-sm font-bold transition-all
              {currentStep > i + 1
                ? 'bg-green-500 text-white'
                : currentStep === i + 1
                  ? 'bg-brand-primary text-white'
                  : 'bg-warm-gray-300 text-warm-gray-600'}"
            >
              {#if currentStep > i + 1}
                ✓
              {:else}
                {i + 1}
              {/if}
            </div>
            {#if i < totalSteps - 1}
              <div
                class="flex-1 h-1 mx-2 rounded {currentStep > i + 1
                  ? 'bg-green-500'
                  : 'bg-warm-gray-300'}"
              ></div>
            {/if}
          </div>
        {/each}
      </div>
      <div class="flex justify-between text-xs text-warm-gray-600">
        <span class={currentStep === 1 ? 'font-bold text-brand-primary' : ''}>歡迎</span>
        <span class={currentStep === 2 ? 'font-bold text-brand-primary' : ''}>路徑設定</span>
        <span class={currentStep === 3 ? 'font-bold text-brand-primary' : ''}>密碼設定</span>
      </div>
    </div>

    <div class="p-8">
      <!-- 步驟 1: 歡迎頁面 -->
      {#if currentStep === 1}
        <div class="text-center space-y-6">
          <img
            src="/logo.png"
            alt="TheraNotes"
            class="w-24 h-24 mx-auto drop-shadow-lg animate-bounce"
          />
          <div>
            <h1 class="text-4xl font-bold text-warm-gray-900 mb-3">歡迎使用 TheraNotes</h1>
            <p class="text-lg text-warm-gray-700 mb-2">心理諮商個案管理系統</p>
            <p class="text-sm text-warm-gray-600">安全 · 本地 · 專業</p>
          </div>

          <div class="bg-cream-100 p-6 rounded-lg text-left space-y-4">
            <h3 class="text-lg font-semibold text-warm-gray-900 mb-3">
              請問您是否已有 TheraNotes 資料庫檔案?
            </h3>
            <div class="space-y-3">
              <button
                onclick={() => selectDbMode(true)}
                class="w-full p-4 bg-cream-50 hover:bg-brand-secondary border-2 border-warm-gray-300 hover:border-brand-primary rounded-lg transition-all text-left"
              >
                <div class="flex items-start gap-3">
                  <div
                    class="w-8 h-8 rounded-full bg-green-500 text-white flex items-center justify-center flex-shrink-0 font-bold"
                  >
                    ✓
                  </div>
                  <div>
                    <p class="font-medium text-warm-gray-900">是，我有現有的資料庫檔案</p>
                    <p class="text-sm text-warm-gray-600">我將選擇現有的 TheraNotes 資料庫檔案</p>
                  </div>
                </div>
              </button>

              <button
                onclick={() => selectDbMode(false)}
                class="w-full p-4 bg-cream-50 hover:bg-brand-secondary border-2 border-warm-gray-300 hover:border-brand-primary rounded-lg transition-all text-left"
              >
                <div class="flex items-start gap-3">
                  <div
                    class="w-8 h-8 rounded-full bg-brand-primary text-white flex items-center justify-center flex-shrink-0 font-bold"
                  >
                    +
                  </div>
                  <div>
                    <p class="font-medium text-warm-gray-900">否，這是全新安裝</p>
                    <p class="text-sm text-warm-gray-600">我將選擇一個資料夾來存放新的資料庫</p>
                  </div>
                </div>
              </button>
            </div>
          </div>

          <div class="bg-blue-50 p-4 rounded-lg border border-blue-200 text-left">
            <p class="text-sm text-warm-gray-700 mb-2">
              <span class="font-semibold">💡 說明：</span>
            </p>
            <ul class="text-xs text-warm-gray-600 space-y-1">
              <li>• 如果您之前在其他電腦或位置使用過 TheraNotes，請選擇「是」</li>
              <li>• 如果這是第一次使用 TheraNotes，請選擇「否」</li>
              <li>• 完成設定後，我們會請您設定資料庫密碼來保護您的個案資料</li>
            </ul>
          </div>
        </div>

        <!-- 步驟 2: 路徑設定 -->
      {:else if currentStep === 2}
        <div class="space-y-6">
          <div class="text-center">
            <h2 class="text-2xl font-bold text-warm-gray-900 mb-2">
              {hasExistingDb ? '選擇現有的資料庫檔案' : '選擇資料庫儲存資料夾'}
            </h2>
            <p class="text-sm text-warm-gray-600">
              {hasExistingDb
                ? '請選擇您現有的 TheraNotes 資料庫檔案'
                : '請選擇您希望將資料庫儲存在哪個資料夾'}
            </p>
          </div>

          {#if message}
            <div
              class="p-4 rounded-lg {message.type === 'success'
                ? 'bg-green-100 text-green-800'
                : 'bg-red-100 text-red-800'}"
            >
              {message.text}
            </div>
          {/if}

          <div class="space-y-4">
            {#if hasExistingDb}
              <!-- 選擇現有資料庫檔案 -->
              <div class="p-4 bg-cream-100 rounded-lg border-2 border-warm-gray-300">
                <p class="text-sm font-medium text-warm-gray-800 mb-2">
                  請選擇您的 TheraNotes 資料庫檔案（.tndb 或舊版的 .db）：
                </p>
                <div class="flex gap-2">
                  <input
                    type="text"
                    bind:value={selectedPath}
                    placeholder="點擊瀏覽選擇 .tndb 或 .db 檔案"
                    readonly
                    class="flex-1 px-3 py-2 border border-warm-gray-300 rounded-lg focus:outline-none focus:ring-2 focus:ring-brand-primary text-sm bg-cream-50"
                  />
                  <button
                    onclick={selectCustomPath}
                    class="px-4 py-2 bg-brand-primary hover:bg-brand-primary-dark text-white rounded-lg transition-colors text-sm font-medium whitespace-nowrap"
                  >
                    瀏覽檔案...
                  </button>
                </div>
              </div>

              <div class="bg-blue-50 p-4 rounded-lg border border-blue-200">
                <p class="text-sm text-warm-gray-700 font-medium mb-2">💡 說明：</p>
                <ul class="text-xs text-warm-gray-600 space-y-1">
                  <li>
                    • 請選擇您之前使用的資料庫檔案；舊版的 .db 會在登入時升級為 .tndb，原檔保留
                  </li>
                  <li>• 檔案可能位於其他電腦、外接硬碟或雲端同步資料夾中</li>
                  <li>• 選擇後，系統會記住此檔案所在位置</li>
                  <li>• 下一步需要輸入該資料庫的密碼</li>
                </ul>
              </div>
            {:else}
              <!-- 選擇新資料夾(現有功能) -->
              <label class="block text-sm font-medium text-warm-gray-700 mb-2">選擇資料夾</label>
              <div class="space-y-2">
                {#each defaultDbPaths as path}
                  <label
                    class="flex items-center p-4 bg-cream-100 rounded-lg border-2 transition-all cursor-pointer
                    {selectedPath === path
                      ? 'border-brand-primary bg-brand-secondary'
                      : 'border-warm-gray-300 hover:border-brand-primary hover:bg-cream-100'}"
                  >
                    <input
                      type="radio"
                      name="dbPath"
                      value={path}
                      bind:group={selectedPath}
                      class="mr-3 w-5 h-5"
                    />
                    <div class="flex-1">
                      <span class="text-sm font-medium text-warm-gray-800 break-all">{path}</span>
                      <div class="flex gap-2 mt-1">
                        {#if path.includes('P:\\')}
                          <span class="px-2 py-1 bg-blue-100 text-blue-800 text-xs rounded">
                            P槽 (雲端同步)
                          </span>
                        {:else if path.includes('AppData')}
                          <span class="px-2 py-1 bg-green-100 text-green-800 text-xs rounded">
                            本機 (建議)
                          </span>
                        {/if}
                      </div>
                    </div>
                  </label>
                {/each}

                <!-- 自訂資料夾 -->
                <div class="p-4 bg-cream-100 rounded-lg border-2 border-warm-gray-300">
                  <p class="text-sm font-medium text-warm-gray-800 mb-2">或選擇自訂資料夾：</p>
                  <div class="flex gap-2">
                    <input
                      type="text"
                      bind:value={selectedPath}
                      placeholder="輸入資料夾路徑或點擊瀏覽"
                      class="flex-1 px-3 py-2 border border-warm-gray-300 rounded-lg focus:outline-none focus:ring-2 focus:ring-brand-primary text-sm"
                    />
                    <button
                      onclick={selectCustomPath}
                      class="px-4 py-2 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 rounded-lg transition-colors text-sm font-medium whitespace-nowrap"
                    >
                      瀏覽資料夾...
                    </button>
                  </div>
                </div>
              </div>

              <div class="bg-blue-50 p-4 rounded-lg border border-blue-200">
                <p class="text-sm text-warm-gray-700 font-medium mb-2">💡 建議：</p>
                <ul class="text-xs text-warm-gray-600 space-y-1">
                  <li>• 首次使用建議選擇「本機」位置（AppData）</li>
                  <li>• 如果需要在多台電腦間同步，可選擇您的雲端硬碟同步資料夾</li>
                  <li>• 資料庫檔案 (TheraNotes.tndb) 會自動建立在您選擇的資料夾中</li>
                  <li>• 請確保該位置有足夠的儲存空間和寫入權限</li>
                </ul>
              </div>
            {/if}
          </div>

          <div class="flex gap-3">
            <button
              onclick={prevStep}
              disabled={loading}
              class="px-6 py-3 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 font-semibold rounded-lg transition-colors duration-200 disabled:opacity-50 disabled:cursor-not-allowed"
            >
              ← 上一步
            </button>
            <button
              onclick={handlePathSubmit}
              disabled={loading || !selectedPath}
              class="flex-1 px-6 py-3 bg-brand-primary hover:bg-brand-primary-dark text-white font-semibold rounded-lg transition-colors duration-200 disabled:opacity-50 disabled:cursor-not-allowed"
            >
              {loading ? '設定中...' : '下一步：設定密碼 →'}
            </button>
          </div>
        </div>

        <!-- 步驟 3: 密碼設定 -->
      {:else if currentStep === 3}
        <div class="space-y-6">
          <div class="text-center">
            <h2 class="text-2xl font-bold text-warm-gray-900 mb-2">
              {hasExistingDb ? '輸入資料庫密碼' : '設定資料庫密碼'}
            </h2>
            <p class="text-sm text-warm-gray-600">
              {hasExistingDb
                ? '請輸入您的資料庫密碼以解鎖'
                : '請設定一個安全的密碼來保護您的個案資料'}
            </p>
          </div>

          {#if message}
            <div
              class="p-4 rounded-lg {message.type === 'success'
                ? 'bg-green-100 text-green-800'
                : 'bg-red-100 text-red-800'}"
            >
              {message.text}
            </div>
          {/if}

          <form
            class="space-y-4"
            onsubmit={(e) => {
              e.preventDefault();
              handlePasswordSubmit();
            }}
          >
            <div>
              <label for="password" class="block text-sm font-medium text-warm-gray-700 mb-2">
                密碼
              </label>
              <input
                id="password"
                type="password"
                bind:value={password}
                placeholder="請輸入密碼"
                disabled={loading}
                class="w-full px-4 py-3 border border-warm-gray-300 rounded-lg focus:outline-none focus:ring-2 focus:ring-brand-primary bg-cream-100 text-warm-gray-900 placeholder-warm-gray-400"
              />
            </div>

            {#if !hasExistingDb}
              <div>
                <label
                  for="confirm-password"
                  class="block text-sm font-medium text-warm-gray-700 mb-2"
                >
                  確認密碼
                </label>
                <input
                  id="confirm-password"
                  type="password"
                  bind:value={confirmPassword}
                  placeholder="請再次輸入密碼"
                  disabled={loading}
                  class="w-full px-4 py-3 border border-warm-gray-300 rounded-lg focus:outline-none focus:ring-2 focus:ring-brand-primary bg-cream-100 text-warm-gray-900 placeholder-warm-gray-400"
                />
              </div>
            {/if}

            {#if passwordError}
              <p class="text-sm font-semibold text-red-600">{passwordError}</p>
            {/if}

            {#if hasExistingDb}
              <div class="bg-blue-50 p-4 rounded-lg border border-blue-200">
                <p class="text-sm text-warm-gray-700">
                  <span class="font-semibold">💡 提示：</span>
                  請輸入您之前為此資料庫設定的密碼。
                </p>
              </div>
            {:else}
              <div class="bg-yellow-50 p-4 rounded-lg border border-yellow-200">
                <p class="text-sm text-warm-gray-700 mb-2">
                  <span class="font-semibold">⚠️ 重要提醒：</span>
                </p>
                <ul class="text-xs text-warm-gray-600 space-y-1">
                  <li>• 請務必記住此密碼，遺失後無法找回</li>
                  <li>• 密碼長度建議至少 8 個字元</li>
                  <li>• 建議使用英文、數字和符號的組合</li>
                  <li>• 不要使用過於簡單或容易被猜到的密碼</li>
                </ul>
              </div>
            {/if}

            <div class="flex gap-3">
              <button
                type="button"
                onclick={prevStep}
                disabled={loading}
                class="px-6 py-3 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 font-semibold rounded-lg transition-colors duration-200 disabled:opacity-50 disabled:cursor-not-allowed"
              >
                ← 上一步
              </button>
              <button
                type="submit"
                disabled={loading || !password || (!hasExistingDb && !confirmPassword)}
                class="flex-1 px-6 py-3 bg-brand-primary hover:bg-brand-primary-dark text-white font-semibold rounded-lg transition-colors duration-200 disabled:opacity-50 disabled:cursor-not-allowed"
              >
                {#if loading}
                  {hasExistingDb ? '解鎖中...' : '設定中...'}
                {:else}
                  {hasExistingDb ? '解鎖並進入系統 ✓' : '完成設定 ✓'}
                {/if}
              </button>
            </div>
          </form>
        </div>
      {/if}
    </div>
  </div>
</div>

{#if showUpgradeDialog}
  <UpgradeConfirmDialog
    isUpgrading={loading}
    onConfirm={() => handlePasswordSubmit(true)}
    onCancel={() => (showUpgradeDialog = false)}
  />
{/if}

<style>
  @keyframes bounce {
    0%,
    100% {
      transform: translateY(0);
    }
    50% {
      transform: translateY(-10px);
    }
  }

  .animate-bounce {
    animation: bounce 2s ease-in-out infinite;
  }
</style>
