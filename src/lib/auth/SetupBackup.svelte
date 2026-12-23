<!--
  首次設定的最後一步（畫布沒有，奕宏 2026-12-23 核對使用體驗建議時決定加入）：
  保存還原碼之後詢問是否自動備份，預設開啟。存不了時仍進入程式，並說明可到設定頁再試一次。
-->
<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog';
  import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';
  import { saveBackupChoices, type BackupSettings } from '#lib/settings/backup.ts';
  import Button from '#lib/ui/Button.svelte';
  import { showProblem } from '#lib/ui/toast.svelte.ts';
  import AuthLayout from './AuthLayout.svelte';

  type Props = {
    settings: BackupSettings;
    ondone: () => void;
  };
  let { settings, ondone }: Props = $props();

  const uid = $props.id();

  let enabled = $state(true);
  /** 使用者選的資料夾，null 是預設的位置 */
  // svelte-ignore state_referenced_locally
  let chosen = $state<string | null>(settings.backup_dir);
  let folder = $derived(chosen ?? settings.default_folder);
  let busy = $state(false);

  // 前一個畫面的按鈕已消失，焦點從新的標題開始
  const focusTitle = (node: HTMLElement) => node.focus({ preventScroll: true });

  async function chooseFolder() {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        defaultPath: chosen ?? undefined
      });
      if (typeof selected === 'string') {
        chosen = selected === settings.default_folder ? null : selected;
      }
    } catch (error) {
      console.error('選擇備份資料夾失敗:', error);
    }
  }

  async function finish() {
    if (busy) return;
    busy = true;
    try {
      await saveBackupChoices({ ...settings, enabled, backup_dir: enabled ? chosen : null });
    } catch (error) {
      console.error('儲存備份設定失敗:', error);
      // 選擇不啟用時，沒有存到的結果相同，不必打擾
      if (enabled) showProblem(t('setup.backup.failed'), t('setup.backup.failed.next'));
    }
    ondone();
  }
</script>

<AuthLayout step={4}>
  <div class="auth-head">
    <h1 class="auth-title" tabindex="-1" {@attach focusTitle}>{t('setup.backup.title')}</h1>
    <p class="auth-cap">{t('setup.backup.help')}</p>
  </div>
  <label class="tn-check tn-switch switch">
    <span>{t('settings.backup.enabled')}</span>
    <input type="checkbox" bind:checked={enabled} disabled={busy} />
  </label>
  <!-- 關閉時仍佔著原本的高度：外框置中，高度一變開關就會移開 -->
  <div class="details">
    <div class="on" style:visibility={enabled ? null : 'hidden'}>
      <span class="name" id="{uid}-folder">{t('settings.backup.folder')}</span>
      <div class="place">
        <span class="auth-mono path">{folder}</span>
        {#if chosen}
          <Button variant="ghost" disabled={busy} onclick={() => (chosen = null)}>
            {t('settings.backup.folder.reset')}
          </Button>
        {/if}
        <Button disabled={busy} onclick={chooseFolder} aria-describedby="{uid}-folder">
          {t('common.browse')}
        </Button>
      </div>
      <span class="auth-cap">
        {t(chosen ? 'settings.backup.folder.help' : 'settings.backup.folder.default')}
      </span>
      <p class="auth-cap frequency">
        {t('setup.backup.later', {
          frequency: t(`settings.backup.frequency.${settings.frequency}` as MessageKey)
        })}
      </p>
    </div>
    {#if !enabled}<p class="auth-cap">{t('setup.backup.off')}</p>{/if}
  </div>
  <div class="auth-actions">
    <span class="spacer"></span>
    <Button variant="primary" disabled={busy} onclick={finish}>{t('recoveryCode.start')}</Button>
  </div>
</AuthLayout>

<style>
  .switch {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    font-size: 14px;
    font-weight: 500;
  }
  .details {
    display: grid;
  }
  .details > * {
    grid-area: 1 / 1;
    min-width: 0;
  }
  .frequency {
    margin-top: 10px;
  }
  .on {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .name {
    font-size: 14px;
    font-weight: 500;
  }
  .place {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .path {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
</style>
