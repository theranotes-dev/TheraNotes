<!--
  修改密碼（畫布 A32），進行中顯示 A53，完成後顯示新的還原碼（A31 的內容）。
  密碼一改，先前的還原碼就失效，所以修改後一定會換發並顯示新的還原碼。
-->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import '#lib/auth/auth.css';
  import Notice from '#lib/auth/Notice.svelte';
  import PasswordField from '#lib/auth/PasswordField.svelte';
  import RecoveryCodePanel from '#lib/auth/RecoveryCodePanel.svelte';
  import {
    MIN_PASSWORD_LENGTH,
    WRONG_PASSWORD,
    today,
    type RecoveryCodeInfo
  } from '#lib/auth/recoveryCode.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import Loader from '#lib/ui/Loader.svelte';

  type Props = {
    open?: boolean;
    /** 資料庫檔案的完整路徑，顯示在還原碼下方 */
    path: string;
    /** 密碼已修改（不論之後是否顯示還原碼） */
    onchanged?: () => void;
  };

  let { open = $bindable(false), path, onchanged }: Props = $props();

  let phase = $state<'form' | 'working' | 'code'>('form');
  let current = $state('');
  let next = $state('');
  let confirm = $state('');
  let tried = $state(false);
  let wrongCurrent = $state(false);
  let failure = $state('');
  let codeInfo = $state<RecoveryCodeInfo | null>(null);
  let saved = $state(false);

  let invalidNew = $derived([...next].length < MIN_PASSWORD_LENGTH || next === current);
  let mismatch = $derived(next !== confirm);

  function reset() {
    phase = 'form';
    current = next = confirm = '';
    tried = wrongCurrent = saved = false;
    failure = '';
    codeInfo = null;
  }

  function close() {
    open = false;
    reset();
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    tried = true;
    wrongCurrent = false;
    failure = '';
    if (!current || invalidNew || mismatch) return;

    phase = 'working';
    try {
      const code = await invoke<string | null>('change_database_password', {
        oldPassword: current,
        newPassword: next
      });
      onchanged?.();
      if (code) {
        codeInfo = { code, path, date: today(), kind: 'updated' };
        current = next = confirm = '';
        phase = 'code';
      } else {
        close();
      }
    } catch (e) {
      phase = 'form';
      if (String(e).includes(WRONG_PASSWORD)) {
        wrongCurrent = true;
      } else {
        console.error('修改密碼失敗:', e);
        failure = t('changePassword.failed', { detail: String(e) });
      }
    }
  }
</script>

<Dialog
  bind:open
  title={phase === 'form'
    ? t('changePassword.title')
    : phase === 'code'
      ? t('recoveryCode.saveNew.title')
      : undefined}
  width={phase === 'code' ? 520 : 440}
  closeOnBackdrop={false}
  dismissible={phase === 'form'}
  onclose={reset}
>
  {#if phase === 'form'}
    <form id="change-password-form" class="auth-form fields" onsubmit={submit}>
      <PasswordField
        bind:value={current}
        label={t('password.current')}
        focusOnMount
        error={wrongCurrent ? t('password.error.wrongCurrent') : ''}
      />
      <PasswordField
        bind:value={next}
        label={t('password.new')}
        toggle
        strength
        autocomplete="new-password"
        error={tried && invalidNew ? t('password.rule.minAndDifferent') : ''}
      />
      <PasswordField
        bind:value={confirm}
        label={t('password.confirmNew')}
        autocomplete="new-password"
        error={tried && !invalidNew && mismatch ? t('password.error.mismatch') : ''}
      />
      {#if !(tried && invalidNew)}
        <span class="auth-cap">{t('password.rule.minAndDifferent')}</span>
      {/if}
      <Notice>{t('changePassword.notice')}</Notice>
      {#if failure}
        <p class="auth-cap failure" role="alert">{failure}</p>
      {/if}
    </form>
  {:else if phase === 'working'}
    <Loader class="centered" label={t('changePassword.progress.title')} />
    <p class="centered-text">{t('changePassword.progress.help')}</p>
    <div class="progress" role="progressbar" aria-label={t('changePassword.progress.title')}>
      <div></div>
    </div>
    <span class="auth-cap centered-text">{t('changePassword.progress.after')}</span>
  {:else if codeInfo}
    <p class="auth-cap">{t('recoveryCode.saveNew.help.passwordChanged')}</p>
    <RecoveryCodePanel info={codeInfo} bind:saved />
  {/if}

  {#snippet actions()}
    {#if phase === 'form'}
      <Button onclick={close}>{t('common.cancel')}</Button>
      <Button variant="primary" type="submit" form="change-password-form" disabled={!current}>
        {t('changePassword.submit')}
      </Button>
    {:else if phase === 'code'}
      <Button variant="primary" disabled={!saved} onclick={close}>{t('common.done')}</Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .fields {
    gap: 12px;
  }
  .failure {
    color: var(--danger);
  }
  :global(.tn-loader.centered) {
    align-self: center;
    margin-top: 4px;
  }
  .centered-text {
    text-align: center;
  }
  /* 重新加密沒有可靠的進度可回報，用來回移動的進度條表示仍在進行 */
  .progress {
    height: 6px;
    border-radius: 3px;
    background: var(--line);
    overflow: hidden;
  }
  .progress div {
    width: 40%;
    height: 100%;
    border-radius: 3px;
    background: var(--brand);
    animation: slide 1.6s ease-in-out infinite alternate;
  }
  @keyframes slide {
    from {
      transform: translateX(0);
    }
    to {
      transform: translateX(150%);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .progress div {
      width: 100%;
      animation: none;
      opacity: 0.5;
    }
  }
</style>
