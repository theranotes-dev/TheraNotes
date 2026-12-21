<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { ask, open } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';
  import BackupDialog from '../BackupDialog.svelte';
  import RestoreDialog from '../RestoreDialog.svelte';

  // 備份相關狀態
  let showBackupDialog = $state(false);
  let showRestoreDialog = $state(false);
  let backupSettings = $state<{
    enabled: boolean;
    backup_dir: string | null;
    frequency: string;
    keep_days: number;
    keep_count: number;
    last_backup_time: string | null;
  }>({
    enabled: false,
    backup_dir: null,
    frequency: 'weekly',
    keep_days: 7,
    keep_count: 7,
    last_backup_time: null
  });
  let backupLoading = $state(false);
  let backupMessage = $state<{ type: 'success' | 'error'; text: string } | null>(null);
  const backupDirInputId = `backup-dir-input-${Math.random().toString(36).slice(2)}`;
  const backupFrequencySelectId = `backup-frequency-select-${Math.random().toString(36).slice(2)}`;
  const backupKeepCountInputId = `backup-keep-count-${Math.random().toString(36).slice(2)}`;
  let backupUsage = $state<{ count: number; totalBytes: number } | null>(null);

  // 舊版附件：已移入資料庫、但先前選擇保留的未加密原檔
  let legacyOriginals = $state(0);
  let legacyCleaning = $state(false);

  onMount(async () => {
    await loadBackupSettings();
    await loadLegacyOriginals();
  });

  // 手動備份視窗關閉後更新份數與占用空間
  let backupDialogWasOpen = false;
  $effect(() => {
    if (showBackupDialog) {
      backupDialogWasOpen = true;
    } else if (backupDialogWasOpen) {
      backupDialogWasOpen = false;
      loadBackupUsage();
    }
  });

  async function loadLegacyOriginals() {
    try {
      legacyOriginals = await invoke<number>('count_legacy_attachment_originals');
    } catch {
      legacyOriginals = 0;
    }
  }

  async function deleteLegacyOriginals() {
    const confirmed = await ask(
      `將刪除資料庫資料夾中 ${legacyOriginals} 個未加密的舊版附件檔案。附件內容已存於資料庫，刪除後仍可於個案資料中開啟。`,
      { title: '刪除舊版附件原檔', kind: 'warning', okLabel: '刪除', cancelLabel: '取消' }
    );
    if (!confirmed) return;

    legacyCleaning = true;
    try {
      const removed = await invoke<number>('delete_legacy_attachment_originals');
      showBackupMessage('success', `已刪除 ${removed} 個舊版附件原檔`);
    } catch {
      showBackupMessage('error', '刪除舊版附件原檔失敗');
    } finally {
      legacyCleaning = false;
      await loadLegacyOriginals();
    }
  }

  async function loadBackupSettings() {
    try {
      backupSettings = await invoke('get_backup_settings');

      // 如果沒有設定備份資料夾，使用當前資料庫目錄作為預設值
      if (!backupSettings.backup_dir) {
        const currentDbDir = await invoke<string>('get_current_db_dir');
        backupSettings.backup_dir = currentDbDir;
      }
    } catch (error) {
      console.error('載入備份設定失敗:', error);
    }
    await loadBackupUsage();
  }

  async function loadBackupUsage() {
    if (!backupSettings.backup_dir) {
      backupUsage = null;
      return;
    }
    try {
      backupUsage = await invoke<{ count: number; totalBytes: number }>('backup_summary', {
        backupDir: backupSettings.backup_dir
      });
    } catch (error) {
      console.error('讀取備份資料夾失敗:', error);
      backupUsage = null;
    }
  }

  function formatBytes(bytes: number): string {
    if (bytes < 1024 * 1024) {
      return `${Math.max(1, Math.round(bytes / 1024))} KB`;
    }
    if (bytes < 1024 * 1024 * 1024) {
      return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    }
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }

  function normalizeKeepCount() {
    const value = Math.round(Number(backupSettings.keep_count));
    backupSettings.keep_count = Number.isFinite(value) ? Math.min(100, Math.max(1, value)) : 7;
  }

  async function selectBackupDir() {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: '選擇自動備份資料夾'
      });

      if (selected && typeof selected === 'string') {
        backupSettings.backup_dir = selected;
        await loadBackupUsage();
      }
    } catch (error) {
      console.error('選擇備份資料夾失敗:', error);
    }
  }

  async function saveBackupSettings() {
    backupLoading = true;
    backupMessage = null;

    try {
      await invoke('save_backup_settings', { settings: backupSettings });
      showBackupMessage('success', '自動備份設定已儲存');
    } catch (error) {
      console.error('儲存備份設定失敗:', error);
      showBackupMessage('error', `儲存失敗: ${error}`);
    } finally {
      backupLoading = false;
    }
  }

  async function cleanupOldBackups() {
    if (!backupSettings.backup_dir) {
      showBackupMessage('error', '請先設定備份資料夾');
      return;
    }

    backupLoading = true;
    backupMessage = null;

    try {
      const deletedCount = await invoke<number>('cleanup_old_backups', {
        backupDir: backupSettings.backup_dir,
        keepCount: backupSettings.keep_count
      });

      showBackupMessage('success', `已清理 ${deletedCount} 個舊備份檔案`);
      await loadBackupUsage();
    } catch (error) {
      console.error('清理舊備份失敗:', error);
      showBackupMessage('error', `清理失敗: ${error}`);
    } finally {
      backupLoading = false;
    }
  }

  function showBackupMessage(type: 'success' | 'error', text: string) {
    backupMessage = { type, text };
    setTimeout(() => {
      backupMessage = null;
    }, 5000);
  }
</script>

<div class="space-y-6">
  <div class="bg-cream-100 p-6 rounded-lg">
    <h3 class="text-lg font-semibold text-warm-gray-900 mb-4">資料備份與還原</h3>

    {#if backupMessage}
      <div
        class="mb-4 p-4 rounded-lg {backupMessage.type === 'success'
          ? 'bg-green-100 text-green-800'
          : 'bg-red-100 text-red-800'}"
      >
        {backupMessage.text}
      </div>
    {/if}

    <!-- 手動備份/還原按鈕 -->
    <div class="flex gap-2 mb-6">
      <button
        onclick={() => (showBackupDialog = true)}
        class="flex-1 px-4 py-3 bg-brand-primary hover:bg-brand-primary-dark text-white font-medium rounded-lg transition-colors flex items-center justify-center gap-2"
      >
        <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path
            stroke-linecap="round"
            stroke-linejoin="round"
            stroke-width="2"
            d="M8 7H5a2 2 0 00-2 2v9a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-3m-1 4l-3 3m0 0l-3-3m3 3V4"
          ></path>
        </svg>
        立即備份
      </button>
      <button
        onclick={() => (showRestoreDialog = true)}
        class="flex-1 px-4 py-3 bg-orange-600 hover:bg-orange-700 text-white font-medium rounded-lg transition-colors flex items-center justify-center gap-2"
      >
        <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path
            stroke-linecap="round"
            stroke-linejoin="round"
            stroke-width="2"
            d="M4 16v1a3 3 0 003 3h10a3 3 0 003-3v-1m-4-8l-4-4m0 0L8 8m4-4v12"
          ></path>
        </svg>
        還原備份
      </button>
    </div>

    <!-- 自動備份設定 -->
    <div class="bg-cream-50 p-4 rounded-lg border border-warm-gray-200 mb-4">
      <div class="flex items-center justify-between mb-4">
        <h4 class="font-semibold text-warm-gray-900">自動備份設定</h4>
        <label class="flex items-center gap-2 cursor-pointer">
          <input
            type="checkbox"
            bind:checked={backupSettings.enabled}
            onchange={saveBackupSettings}
            disabled={backupLoading}
          />
          <span class="text-sm font-medium">啟用自動備份</span>
        </label>
      </div>

      {#if backupSettings.enabled}
        <div class="space-y-4">
          <!-- 備份資料夾 -->
          <div>
            <label class="block text-sm font-medium text-warm-gray-700 mb-2" for={backupDirInputId}>
              備份資料夾
            </label>
            <div class="flex gap-2">
              <input
                type="text"
                id={backupDirInputId}
                bind:value={backupSettings.backup_dir}
                placeholder="請選擇自動備份資料夾"
                readonly
                class="flex-1 px-3 py-2 border border-warm-gray-300 rounded-lg bg-white text-sm"
              />
              <button
                onclick={selectBackupDir}
                disabled={backupLoading}
                class="px-3 py-2 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 rounded-lg transition-colors text-sm font-medium disabled:opacity-50"
              >
                瀏覽...
              </button>
            </div>
          </div>

          <!-- 備份頻率 -->
          <div>
            <label
              class="block text-sm font-medium text-warm-gray-700 mb-2"
              for={backupFrequencySelectId}
            >
              備份頻率
            </label>
            <select
              id={backupFrequencySelectId}
              bind:value={backupSettings.frequency}
              onchange={saveBackupSettings}
              disabled={backupLoading}
              class="w-full px-3 py-2 border border-warm-gray-300 rounded-lg text-sm bg-white"
            >
              <option value="on_startup">每次啟動時</option>
              <option value="on_exit">每次關閉時</option>
              <option value="daily">每天一次</option>
              <option value="weekly">每週一次</option>
            </select>
          </div>

          <!-- 保留份數 -->
          <div>
            <label
              class="block text-sm font-medium text-warm-gray-700 mb-2"
              for={backupKeepCountInputId}
            >
              保留份數
            </label>
            <input
              type="number"
              id={backupKeepCountInputId}
              bind:value={backupSettings.keep_count}
              onchange={() => {
                normalizeKeepCount();
                saveBackupSettings();
              }}
              min="1"
              max="100"
              step="1"
              disabled={backupLoading}
              class="w-full px-3 py-2 border border-warm-gray-300 rounded-lg text-sm bg-white"
            />
            <p class="text-xs text-warm-gray-600 mt-1">
              每次自動備份後僅保留最新的份數，較舊的備份將被刪除。備份包含附件。
            </p>
            {#if backupUsage}
              <p class="text-xs text-warm-gray-600 mt-1" data-testid="backup-usage">
                {backupUsage.count === 0
                  ? '備份資料夾內目前沒有備份'
                  : `目前 ${backupUsage.count} 份，共 ${formatBytes(backupUsage.totalBytes)}`}
              </p>
            {/if}
          </div>

          <!-- 上次備份時間 -->
          {#if backupSettings.last_backup_time}
            <div>
              <p class="block text-sm font-medium text-warm-gray-700 mb-1">上次備份時間</p>
              <p class="text-sm text-warm-gray-800">
                {new Date(backupSettings.last_backup_time).toLocaleString('zh-TW')}
              </p>
            </div>
          {/if}

          <!-- 清理舊備份按鈕 -->
          <button
            onclick={cleanupOldBackups}
            disabled={backupLoading || !backupSettings.backup_dir}
            class="w-full px-4 py-2 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 text-sm font-medium rounded-lg transition-colors disabled:opacity-50"
          >
            {backupLoading ? '清理中...' : '立即清理舊備份'}
          </button>
        </div>
      {/if}
    </div>

    {#if legacyOriginals > 0}
      <!-- 舊版附件原檔：只在仍有未加密原檔時顯示 -->
      <div class="bg-cream-50 p-4 rounded-lg border border-warm-gray-200 mb-4">
        <h4 class="font-semibold text-warm-gray-900 mb-2">舊版附件原檔</h4>
        <p class="text-sm text-warm-gray-700 mb-3">
          資料庫資料夾中仍有 {legacyOriginals} 個未加密的舊版附件檔案，內容已存於資料庫。
        </p>
        <button
          onclick={deleteLegacyOriginals}
          disabled={legacyCleaning}
          class="w-full px-4 py-2 bg-red-500 hover:bg-red-600 text-white text-sm font-medium rounded-lg transition-colors disabled:opacity-50"
        >
          {legacyCleaning ? '刪除中…' : '刪除原檔'}
        </button>
      </div>
    {/if}

    <div class="bg-blue-50 p-4 rounded-lg border border-blue-200 text-sm text-warm-gray-700">
      <p class="font-medium mb-2">📌 備份說明：</p>
      <ul class="space-y-1 text-xs">
        <li>• 備份會複製資料庫檔案，附件一併包含在內</li>
        <li>• 備份檔案會儲存在所選路徑下的 <strong>backups</strong> 子資料夾中</li>
        <li>• 預設備份到與資料庫相同的位置，建議選擇安全位置（外接硬碟、雲端硬碟等）</li>
        <li>• 還原會覆蓋當前資料，請謹慎操作</li>
        <li>• 還原後的登入密碼為備份當時的密碼</li>
      </ul>
    </div>
  </div>
</div>

<!-- 備份對話框 -->
<BackupDialog bind:isOpen={showBackupDialog} />

<!-- 還原對話框 -->
<RestoreDialog bind:isOpen={showRestoreDialog} />
