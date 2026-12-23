<!--
  登入前的所有畫面與它們之間的流程：
  首次設定、登入、找不到資料庫、以還原碼重設密碼、保存還原碼、首次設定最後的自動備份。解鎖成功後把 isAuthenticated 設為 true。

  還原碼的發放時機：
  - 建立新資料庫後。
  - 既有的資料庫（包含由 1.6.x 升級的）登入時還沒有還原碼，就在這次登入後發放一組。
  - 以還原碼重設密碼後（後端換發）。
-->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onDestroy, onMount } from 'svelte';
  import { errorText } from '#lib/errors.ts';
  import type { BackupSettings } from '#lib/settings/backup.ts';
  import RestoreDialog from '#lib/settings/RestoreDialog.svelte';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { withoutClosing } from '#lib/shell/closeGuard.ts';
  import { isAuthenticated } from '#lib/stores/authStore.ts';
  import { noteUpgraded } from '#lib/tour/tour.svelte.ts';
  import Loader from '#lib/ui/Loader.svelte';
  import { authFlow } from './authFlow.svelte.ts';
  import AuthLayout from './AuthLayout.svelte';
  import DatabaseNotFound from './DatabaseNotFound.svelte';
  import LoginForm from './LoginForm.svelte';
  import RecoverCodeStep from './RecoverCodeStep.svelte';
  import RecoverPasswordStep from './RecoverPasswordStep.svelte';
  import SaveRecoveryCode from './SaveRecoveryCode.svelte';
  import SetupBackup from './SetupBackup.svelte';
  import SetupWizard from './SetupWizard.svelte';
  import UpgradeDialog from './UpgradeDialog.svelte';
  import {
    DB_FILE_NOT_FOUND,
    RECOVERY_CODE_INCORRECT,
    UPGRADE_CONFIRMATION_REQUIRED,
    WRONG_PASSWORD,
    today,
    type RecoveryCodeInfo
  } from './recoveryCode.ts';
  import {
    DATABASE_EMPTY,
    DB_NEWER_THAN_APP,
    isUpgradeFailure,
    toUnlockFailure,
    type UnlockFailure
  } from './unlockFailure.ts';

  type DatabaseLocation = {
    path: string;
    exists: boolean;
    /** 檔案在，但裡面沒有資料庫 */
    empty?: boolean;
    recoveryAvailable: boolean;
    /** 檔案不在時，預設的資料夾裡另有的資料庫 */
    fallback?: { path: string; modified: string | null } | null;
  };
  type View =
    | 'loading'
    | 'setup'
    | 'login'
    | 'notFound'
    | 'recoverCode'
    | 'recoverPassword'
    | 'saveCode'
    | 'backup';

  let view = $state<View>('loading');
  let location = $state<DatabaseLocation>({ path: '', exists: false, recoveryAvailable: false });
  /** 還沒有任何設定（第一次開啟程式）：首次設定不能返回登入 */
  let firstRun = $state(false);

  let busy = $state(false);
  /** 目前的錯誤說明；存成函式，切換語言時文字跟著換 */
  let problem = $state.raw<(() => string) | null>(null);
  let error = $derived(problem?.() ?? '');

  // 需要升級的那一次登入：先詢問，確認後升級，沒有完成時可再試一次
  let upgrade = $state<{
    password: string;
    create: boolean;
    working: boolean;
    failure: UnlockFailure | null;
  } | null>(null);

  // 以還原碼重設密碼時，通過驗證的還原碼
  let recoveryCode = $state('');

  let codeScreen = $state<{
    info: RecoveryCodeInfo;
    variant: 'created' | 'reset';
    afterSetup: boolean;
    ondone: () => void;
  } | null>(null);

  let showRestore = $state(false);
  /** 這次開啟程式後曾經無法登入 */
  let signInFailed = $state(false);

  onMount(async () => {
    try {
      firstRun = await invoke<boolean>('is_first_run');
    } catch (e) {
      console.error('檢查首次執行失敗:', e);
    }
    if (firstRun) {
      view = 'setup';
    } else {
      await showLogin();
    }
  });

  // 做到一半不能中斷時，先不處理從檔案總管或 Finder 開啟的資料庫
  $effect(() => {
    authFlow.occupied =
      busy ||
      showRestore ||
      upgrade !== null ||
      ['loading', 'recoverPassword', 'saveCode', 'backup'].includes(view);
    authFlow.missing = view === 'notFound';
  });
  onDestroy(() => (authFlow.occupied = authFlow.missing = false));

  async function refreshLocation() {
    try {
      location = await invoke<DatabaseLocation>('database_location');
    } catch (e) {
      console.error('讀取資料庫位置失敗:', e);
    }
  }

  /** 回到登入頁；資料庫檔案不在時改顯示「找不到資料庫」 */
  async function showLogin() {
    problem = null;
    busy = false;
    recoveryCode = '';
    await refreshLocation();
    view = location.exists ? 'login' : 'notFound';
    if (location.exists && location.empty) explainEmpty();
  }

  /** 檔案沒有內容，輸入密碼也無法登入：先說明，並提供「由備份還原」 */
  function explainEmpty() {
    signInFailed = true;
    problem = () => t('auth.login.empty');
  }

  async function openFallback() {
    if (!location.fallback || busy) return;
    busy = true;
    problem = null;
    try {
      await invoke('set_existing_db_path', { dbFilePath: location.fallback.path });
      await showLogin();
    } catch (e) {
      console.error('變更資料庫位置失敗:', e);
      problem = () => t('openFile.failed.next');
      busy = false;
    }
  }

  function enter() {
    isAuthenticated.set(true);
  }

  let backupSettings = $state.raw<BackupSettings | null>(null);

  /** 首次設定的最後一步：是否自動備份。讀不到設定時直接進入，之後可在設定頁啟用 */
  async function offerBackup() {
    try {
      backupSettings = await invoke<BackupSettings>('get_backup_settings');
      view = 'backup';
    } catch (e) {
      console.error('讀取備份設定失敗:', e);
      enter();
    }
  }

  /**
   * 以密碼解鎖（create 為 true 時建立新資料庫），成功後進入程式；
   * 資料庫還沒有還原碼時，先發放一組並顯示保存畫面。
   */
  async function unlock(
    password: string,
    options: { create?: boolean; confirmUpgrade?: boolean; failureKey?: FailureKey } = {}
  ) {
    const { create = false, confirmUpgrade = false, failureKey = 'auth.login.failed' } = options;
    busy = true;
    problem = null;
    try {
      const work = () =>
        invoke('unlock_database', { password, createIfNotExists: create, confirmUpgrade });
      // 升級途中不接受關閉視窗
      await (confirmUpgrade ? withoutClosing(work) : work());
    } catch (e) {
      busy = false;
      const failure = toUnlockFailure(e);
      if (failure.code === UPGRADE_CONFIRMATION_REQUIRED && !confirmUpgrade) {
        // 密碼正確，但資料庫需要升級：先詢問
        upgrade = { password, create, working: false, failure: null };
        return;
      }
      if (isUpgradeFailure(failure)) {
        // 資料維持升級前的樣子，留在對話框說明
        signInFailed = true;
        console.error('升級資料庫失敗:', failure.detail);
        upgrade = { password, create, working: false, failure };
        return;
      }
      upgrade = null;
      if (failure.code === DB_FILE_NOT_FOUND) {
        await showLogin();
      } else if (failure.code === WRONG_PASSWORD) {
        signInFailed = true;
        problem = () => t('auth.login.wrongPassword');
      } else if (failure.code === DATABASE_EMPTY) {
        explainEmpty();
      } else if (failure.code === DB_NEWER_THAN_APP) {
        signInFailed = true;
        problem = () => t('auth.login.newerThanApp');
      } else {
        signInFailed = true;
        console.error('解鎖資料庫失敗:', failure.detail);
        problem = () => t(failureKey, { detail: errorText(failure.detail ?? failure.code) });
      }
      return;
    }

    // 由 1.x 的 .db 升級而來時，導覽換一種說法
    if (confirmUpgrade && location.path.toLowerCase().endsWith('.db')) noteUpgraded();
    const afterSetup = view === 'setup';
    await refreshLocation();
    const code = await issueCodeIfMissing(password);
    busy = false;
    upgrade = null;
    if (code) {
      codeScreen = {
        info: { code, path: location.path, date: today(), kind: 'created' },
        variant: 'created',
        afterSetup,
        ondone: afterSetup ? offerBackup : enter
      };
      view = 'saveCode';
    } else if (afterSetup) {
      await offerBackup();
    } else {
      enter();
    }
  }

  type FailureKey = 'auth.login.failed' | 'setup.password.failed';

  /** 資料庫還沒有還原碼時發放一組。失敗不擋登入，之後可在設定頁產生。 */
  async function issueCodeIfMissing(password: string): Promise<string | null> {
    try {
      if (await invoke<boolean>('has_recovery_code')) return null;
      return await invoke<string>('issue_recovery_code', { password });
    } catch (e) {
      console.error('發放還原碼失敗:', e);
      return null;
    }
  }

  async function confirmUpgrade() {
    if (!upgrade || upgrade.working) return;
    upgrade.working = true;
    await unlock(upgrade.password, { create: upgrade.create, confirmUpgrade: true });
  }

  async function verifyCode(code: string) {
    busy = true;
    problem = null;
    try {
      await invoke('verify_recovery_code', { code });
      recoveryCode = code;
      view = 'recoverPassword';
    } catch (e) {
      const message = String(e);
      if (message.includes(DB_FILE_NOT_FOUND)) {
        await showLogin();
      } else if (message.includes(RECOVERY_CODE_INCORRECT)) {
        problem = () => t('recover.code.wrong');
      } else {
        console.error('驗證還原碼失敗:', e);
        problem = () => t('recover.code.failed', { detail: errorText(e) });
      }
    } finally {
      busy = false;
    }
  }

  async function resetPassword(newPassword: string) {
    busy = true;
    problem = null;
    try {
      const code = await invoke<string>('reset_password_with_recovery_code', {
        code: recoveryCode,
        newPassword
      });
      recoveryCode = '';
      await refreshLocation();
      codeScreen = {
        info: { code, path: location.path, date: today(), kind: 'updated' },
        variant: 'reset',
        afterSetup: false,
        // 保存好新的還原碼後，直接以新密碼登入
        ondone: async () => {
          view = 'login';
          await unlock(newPassword);
        }
      };
      view = 'saveCode';
    } catch (e) {
      const message = String(e);
      if (message.includes(RECOVERY_CODE_INCORRECT)) {
        // 驗證後檔案被換掉之類的少見情況：回到步驟 1 重新輸入
        view = 'recoverCode';
        problem = () => t('recover.code.wrong');
      } else {
        console.error('重設密碼失敗:', e);
        problem = () => t('recover.password.failed', { detail: errorText(e) });
      }
    } finally {
      busy = false;
    }
  }

  function go(next: View) {
    problem = null;
    busy = false;
    view = next;
  }
</script>

{#if view === 'loading'}
  <AuthLayout width={400}>
    <div class="loading"><Loader /></div>
  </AuthLayout>
{:else if view === 'setup'}
  <SetupWizard
    canReturn={!firstRun}
    initialMode={firstRun ? 'new' : 'existing'}
    {busy}
    {error}
    onreturn={showLogin}
    onexisting={() => {
      firstRun = false;
      void showLogin();
    }}
    oncreate={(password) => unlock(password, { create: true, failureKey: 'setup.password.failed' })}
  />
{:else if view === 'login'}
  <LoginForm
    path={location.path}
    {busy}
    {error}
    onsubmit={(password) => unlock(password)}
    onforgot={location.recoveryAvailable ? () => go('recoverCode') : undefined}
    onrestore={signInFailed ? () => (showRestore = true) : undefined}
    onchangelocation={() => go('setup')}
  />
{:else if view === 'notFound'}
  <DatabaseNotFound
    path={location.path}
    fallback={location.fallback}
    {error}
    onusefallback={() => void openFallback()}
    onretry={showLogin}
    onchoose={() => go('setup')}
    onrestore={() => (showRestore = true)}
  />
{:else if view === 'recoverCode'}
  <RecoverCodeStep path={location.path} {busy} {error} onsubmit={verifyCode} oncancel={showLogin} />
{:else if view === 'recoverPassword'}
  <RecoverPasswordStep
    path={location.path}
    {busy}
    {error}
    onsubmit={resetPassword}
    oncancel={showLogin}
  />
{:else if view === 'saveCode' && codeScreen}
  <SaveRecoveryCode
    info={codeScreen.info}
    variant={codeScreen.variant}
    afterSetup={codeScreen.afterSetup}
    ondone={codeScreen.ondone}
  />
{:else if view === 'backup' && backupSettings}
  <SetupBackup settings={backupSettings} ondone={enter} />
{/if}

<!-- 對話框移除的當下 upgrade 已是 null，所以用 ?. 讀取 -->
{#if upgrade}
  <UpgradeDialog
    working={upgrade?.working ?? false}
    failure={upgrade?.failure ?? null}
    onconfirm={confirmUpgrade}
    oncancel={() => {
      upgrade = null;
      busy = false;
    }}
  />
{/if}

<RestoreDialog
  bind:open={showRestore}
  signedIn={false}
  hasCurrent={location.exists && !location.empty}
/>

<style>
  .loading {
    display: flex;
    justify-content: center;
    padding: 24px 0;
  }
</style>
