<!--
  首次設定：歡迎、資料庫位置、設定密碼（畫布 A20、A21、A22）。
  從登入頁按「變更」或找不到資料庫時按「選擇資料庫位置」也會進到這裡，這時第一步可以返回登入。
  選「使用現有資料庫」時不必設定密碼：指定檔案後回到登入頁，以原本的密碼解鎖。
-->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';
  import { errorText } from '#lib/errors.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import AuthLayout from './AuthLayout.svelte';
  import Notice from './Notice.svelte';
  import OptionCard from './OptionCard.svelte';
  import PasswordField from './PasswordField.svelte';
  import { MIN_PASSWORD_LENGTH } from './recoveryCode.ts';

  type Props = {
    /** 第一步是否顯示「返回登入」 */
    canReturn?: boolean;
    /** 正在建立資料庫 */
    busy?: boolean;
    /** 一開始選好的做法。已經用過程式的人多半是要開啟原本的資料庫，不預選「全新開始」 */
    initialMode?: 'new' | 'existing';
    /** 建立資料庫失敗時的訊息 */
    error?: string;
    onreturn?: () => void;
    /** 資料庫位置已指向一個現有的資料庫，接下來到登入頁解鎖 */
    onexisting: () => void;
    /** 位置已設定好，以這組密碼建立新的資料庫 */
    oncreate: (password: string) => void;
  };

  let {
    canReturn = false,
    initialMode = 'new',
    busy = false,
    error = '',
    onreturn,
    onexisting,
    oncreate
  }: Props = $props();

  let step = $state<1 | 2 | 3>(1);
  // svelte-ignore state_referenced_locally
  let mode = $state<'new' | 'existing'>(initialMode);

  // 換到下一步時，按下的按鈕已不在畫面上。把焦點放到新的標題，鍵盤與螢幕閱讀器才接得上
  const focusTitle = (node: HTMLElement) => node.focus({ preventScroll: true });

  // 步驟 2：資料庫位置
  type Place = 'local' | 'pdrive' | 'custom';
  let place = $state<Place>('local');
  let localDir = $state('');
  let pdriveDir = $state('');
  let customDir = $state('');
  let existingFile = $state('');
  let applying = $state(false);
  // 記下是哪一種說明，切換語言時跟著換
  let locationProblem = $state<(() => string) | null>(null);

  // 步驟 3：密碼
  let password = $state('');
  let confirm = $state('');
  let tried = $state(false);
  let passwordField = $state<PasswordField>();
  let confirmField = $state<PasswordField>();
  let tooShort = $derived([...password].length < MIN_PASSWORD_LENGTH);
  let mismatch = $derived(password !== confirm);

  onMount(async () => {
    try {
      // 後端回傳的順序：P 槽的資料夾（存在時才有）、本機的應用程式資料夾
      const dirs = await invoke<string[]>('get_default_db_dirs');
      pdriveDir = dirs.find((dir) => /^p:/i.test(dir)) ?? '';
      localDir = dirs.find((dir) => dir !== pdriveDir) ?? '';
    } catch (e) {
      console.error('讀取預設資料夾失敗:', e);
    }
  });

  // 檔案選擇器一開始就停在建議的本機資料夾。這個資料夾在 macOS 是隱藏的，
  // 不直接帶過去的話，存在裡面的資料庫很難自己找到。
  let pickerStart = $derived(localDir || undefined);

  async function chooseCustomDir() {
    const selected = await open({ directory: true, multiple: false, defaultPath: pickerStart });
    if (typeof selected === 'string') {
      customDir = selected;
      place = 'custom';
    } else if (!customDir) {
      // 沒有選資料夾就按取消：回到本機
      place = 'local';
    }
  }

  async function chooseExistingFile() {
    const selected = await open({
      directory: false,
      multiple: false,
      defaultPath: pickerStart,
      filters: [{ name: 'TheraNotes', extensions: ['tndb', 'db'] }]
    });
    if (typeof selected === 'string') existingFile = selected;
  }

  let chosenDir = $derived(
    place === 'pdrive' ? pdriveDir : place === 'custom' ? customDir : localDir
  );
  let canContinue = $derived(mode === 'existing' ? !!existingFile : !!chosenDir);

  async function applyLocation() {
    if (applying || !canContinue) return;
    applying = true;
    locationProblem = null;
    try {
      if (mode === 'existing') {
        await invoke('set_existing_db_path', { dbFilePath: existingFile });
        onexisting();
        return;
      }
      await invoke('set_custom_db_dir', { newDir: chosenDir, moveExisting: false });
      // 所選資料夾裡已經有資料庫：不建立新的，改為解鎖那一個（沒有內容的檔案不算）
      const location = await invoke<{ exists: boolean; empty?: boolean }>('database_location');
      if (location.exists && !location.empty) {
        onexisting();
        return;
      }
      step = 3;
    } catch (e) {
      console.error('設定資料庫位置失敗:', e);
      locationProblem = () => t('setup.location.failed', { detail: errorText(e) });
    } finally {
      applying = false;
    }
  }

  function submitPassword(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    tried = true;
    if (tooShort || mismatch) {
      (tooShort ? passwordField : confirmField)?.focus();
      return;
    }
    oncreate(password);
  }
</script>

<AuthLayout {step}>
  {#if step === 1}
    <div class="auth-head auth-head-center">
      <img src="/logo.png" width="56" height="56" alt="" />
      <h1 class="auth-title">{t('setup.welcome.title')}</h1>
      <p class="auth-cap">{t('setup.welcome.subtitle')}</p>
    </div>
    <OptionCard name="setup-mode" value="new" bind:group={mode} title={t('setup.mode.new')}>
      {t('setup.mode.new.help')}
    </OptionCard>
    <OptionCard
      name="setup-mode"
      value="existing"
      bind:group={mode}
      title={t('setup.mode.existing')}
    >
      {t('setup.mode.existing.help')}
    </OptionCard>
    <div class="auth-actions">
      {#if canReturn}
        <Button variant="ghost" onclick={() => onreturn?.()}>{t('auth.backToLogin')}</Button>
      {/if}
      <span class="spacer"></span>
      <Button variant="primary" onclick={() => (step = 2)}>{t('common.continue')}</Button>
    </div>
  {:else if step === 2}
    <div class="auth-head">
      <h1 class="auth-title" tabindex="-1" {@attach focusTitle}>{t('setup.location.title')}</h1>
      <p class="auth-cap">
        {mode === 'existing' ? t('setup.mode.existing.help') : t('setup.location.help')}
      </p>
    </div>
    {#if mode === 'existing'}
      <div class="existing">
        <Button disabled={applying} onclick={chooseExistingFile}>
          {t('auth.chooseLocation')}
        </Button>
        {#if existingFile}<span class="auth-mono">{existingFile}</span>{/if}
      </div>
    {:else}
      {#if localDir}
        <OptionCard
          name="setup-place"
          value="local"
          bind:group={place}
          title={t('setup.location.local')}
          disabled={applying}
        >
          <span class="auth-mono">{localDir}</span>
        </OptionCard>
      {/if}
      {#if pdriveDir}
        <OptionCard
          name="setup-place"
          value="pdrive"
          bind:group={place}
          title={t('setup.location.pdrive')}
          disabled={applying}
        >
          <span class="auth-mono">{pdriveDir}</span>
        </OptionCard>
      {/if}
      <OptionCard
        name="setup-place"
        value="custom"
        bind:group={place}
        title={t('setup.location.custom')}
        disabled={applying}
        onselect={chooseCustomDir}
      >
        {#if customDir}
          <span class="auth-mono">{customDir}</span>
        {:else}
          {t('setup.location.custom.help')}
        {/if}
      </OptionCard>
    {/if}
    {#if locationProblem}
      <p class="auth-cap failure" role="alert">{locationProblem()}</p>
    {/if}
    <div class="auth-actions">
      <Button disabled={applying} onclick={() => (step = 1)}>{t('setup.back')}</Button>
      <span class="spacer"></span>
      <Button variant="primary" disabled={applying || !canContinue} onclick={applyLocation}>
        {t('common.continue')}
      </Button>
    </div>
  {:else}
    <div class="auth-head">
      <h1 class="auth-title">{t('setup.password.title')}</h1>
      <p class="auth-cap">{t('setup.password.help')}</p>
    </div>
    <form class="auth-form" onsubmit={submitPassword}>
      <PasswordField
        bind:this={passwordField}
        bind:value={password}
        label={t('password.label')}
        toggle
        strength
        focusOnMount
        autocomplete="new-password"
        disabled={busy}
        error={tried && tooShort ? t('password.rule.min') : ''}
      />
      <PasswordField
        bind:this={confirmField}
        bind:value={confirm}
        label={t('password.confirm')}
        autocomplete="new-password"
        disabled={busy}
        error={tried && !tooShort && mismatch ? t('password.error.mismatch') : ''}
      />
      <Notice>{t('setup.password.notice')}</Notice>
      {#if error}
        <p class="auth-cap failure" role="alert">{error}</p>
      {/if}
      <div class="auth-actions">
        {#if busy}
          <Loader inline size="sm" label={t('setup.password.creating')} />
        {:else}
          <Button onclick={() => (step = 2)}>{t('setup.back')}</Button>
          <span class="spacer"></span>
          <Button variant="primary" type="submit">{t('setup.password.submit')}</Button>
        {/if}
      </div>
    </form>
  {/if}
</AuthLayout>

<style>
  .existing {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
  }
  .failure {
    color: var(--danger);
  }
</style>
