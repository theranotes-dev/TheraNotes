<!-- 重新產生還原碼（畫布 A33），完成後顯示新的還原碼。還沒有還原碼的資料庫也用這個對話框產生第一組。 -->
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import '#lib/auth/auth.css';
  import PasswordField from '#lib/auth/PasswordField.svelte';
  import RecoveryCodePanel from '#lib/auth/RecoveryCodePanel.svelte';
  import { WRONG_PASSWORD, today, type RecoveryCodeInfo } from '#lib/auth/recoveryCode.ts';
  import { errorText } from '#lib/errors.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { withoutClosing } from '#lib/shell/closeGuard.ts';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import Loader from '#lib/ui/Loader.svelte';

  type Props = {
    open?: boolean;
    path: string;
    /** 資料庫目前是否已有還原碼（沒有時是第一次產生，說明文字不同） */
    hasCode: boolean;
    onissued?: () => void;
  };

  let { open = $bindable(false), path, hasCode, onissued }: Props = $props();

  let phase = $state<'form' | 'working' | 'code'>('form');
  let password = $state('');
  let wrong = $state(false);
  let failure = $state('');
  let codeInfo = $state<RecoveryCodeInfo | null>(null);
  let saved = $state(false);
  // 開啟對話框當下是否已有還原碼；產生後外層的 hasCode 會變，標題與說明不跟著跳
  let replacing = $state(true);

  $effect(() => {
    if (open && phase === 'form') replacing = hasCode;
  });

  function reset() {
    phase = 'form';
    password = '';
    wrong = saved = false;
    failure = '';
    codeInfo = null;
  }

  function close() {
    open = false;
    reset();
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!password) return;
    wrong = false;
    failure = '';
    phase = 'working';
    try {
      const code = await withoutClosing(() => invoke<string>('issue_recovery_code', { password }));
      codeInfo = { code, path, date: today(), kind: replacing ? 'updated' : 'created' };
      password = '';
      phase = 'code';
      onissued?.();
    } catch (e) {
      phase = 'form';
      if (String(e).includes(WRONG_PASSWORD)) {
        wrong = true;
      } else {
        console.error('產生還原碼失敗:', e);
        failure = t('regenerateCode.failed', { detail: errorText(e) });
      }
    }
  }
</script>

<Dialog
  bind:open
  label={t('regenerateCode.progress')}
  title={phase === 'code'
    ? replacing
      ? t('recoveryCode.saveNew.title')
      : t('recoveryCode.save.title')
    : phase === 'form'
      ? replacing
        ? t('regenerateCode.title')
        : t('security.recovery.generate')
      : undefined}
  width={phase === 'code' ? 520 : 440}
  closeOnBackdrop={false}
  dismissible={phase === 'form'}
  onclose={reset}
>
  {#if phase === 'form'}
    {#if replacing}
      <p>{t('regenerateCode.help')}</p>
    {:else}
      <p>{t('recoveryCode.save.help')}</p>
    {/if}
    <form id="regenerate-code-form" class="auth-form" onsubmit={submit}>
      <PasswordField
        bind:value={password}
        label={t('regenerateCode.password')}
        focusOnMount
        error={wrong ? t('password.error.wrongCurrent') : ''}
      />
      {#if failure}
        <p class="auth-cap failure" role="alert">{failure}</p>
      {/if}
    </form>
  {:else if phase === 'working'}
    <Loader class="centered" label={t('regenerateCode.progress')} />
  {:else if codeInfo}
    <p class="auth-cap">
      {replacing ? t('recoveryCode.saveNew.help.regenerated') : t('recoveryCode.save.help')}
    </p>
    <RecoveryCodePanel info={codeInfo} bind:saved />
  {/if}

  {#snippet actions()}
    {#if phase === 'form'}
      <Button onclick={close}>{t('common.cancel')}</Button>
      <Button variant="primary" type="submit" form="regenerate-code-form" disabled={!password}>
        {replacing ? t('regenerateCode.submit') : t('security.recovery.generate')}
      </Button>
    {:else if phase === 'code'}
      <Button variant="primary" disabled={!saved} onclick={close}>{t('common.done')}</Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .failure {
    color: var(--danger);
  }
  :global(.tn-loader.centered) {
    align-self: center;
    margin: 4px 0;
  }
</style>
