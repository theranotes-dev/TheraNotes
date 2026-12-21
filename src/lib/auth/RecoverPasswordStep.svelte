<!-- 以還原碼重設密碼，步驟 2：設定新密碼（畫布 A48）。 -->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import AuthLayout from './AuthLayout.svelte';
  import Notice from './Notice.svelte';
  import PasswordField from './PasswordField.svelte';
  import { MIN_PASSWORD_LENGTH } from './recoveryCode.ts';

  type Props = {
    path: string;
    busy?: boolean;
    /** 重設失敗時的訊息 */
    error?: string;
    onsubmit: (password: string) => void;
    oncancel: () => void;
  };

  let { path, busy = false, error = '', onsubmit, oncancel }: Props = $props();

  let password = $state('');
  let confirm = $state('');
  let tried = $state(false);

  let tooShort = $derived([...password].length < MIN_PASSWORD_LENGTH);
  let mismatch = $derived(password !== confirm);

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    tried = true;
    if (tooShort || mismatch) return;
    onsubmit(password);
  }
</script>

<AuthLayout width={440}>
  <div class="auth-head">
    <span class="auth-over">{t('recover.step', { current: 2, total: 2 })}</span>
    <h1 class="auth-title">{t('recover.password.title')}</h1>
    <p class="auth-cap">{t('recover.password.help')}</p>
  </div>
  <form class="auth-form" onsubmit={submit}>
    <PasswordField
      bind:value={password}
      label={t('password.new')}
      toggle
      strength
      focusOnMount
      autocomplete="new-password"
      disabled={busy}
      error={tried && tooShort ? t('password.rule.min') : ''}
    />
    <PasswordField
      bind:value={confirm}
      label={t('password.confirmNew')}
      autocomplete="new-password"
      disabled={busy}
      error={tried && !tooShort && mismatch ? t('password.error.mismatch') : ''}
    />
    {#if !(tried && tooShort)}
      <span class="auth-cap">{t('password.rule.min')}</span>
    {/if}
    <Notice>{t('recover.password.notice')}</Notice>
    {#if error}
      <p class="auth-cap failure" role="alert">{error}</p>
    {/if}
    <div class="auth-actions">
      {#if busy}
        <Loader inline size="sm" label={t('recover.password.resetting')} />
      {:else}
        <Button variant="ghost" onclick={oncancel}>{t('common.cancel')}</Button>
        <span class="spacer"></span>
        <Button variant="primary" type="submit">{t('recover.password.submit')}</Button>
      {/if}
    </div>
  </form>
  <div class="auth-location">
    <span class="auth-cap">{t('auth.location')}</span>
    <div class="auth-mono">{path}</div>
  </div>
</AuthLayout>

<style>
  .failure {
    color: var(--danger);
  }
</style>
