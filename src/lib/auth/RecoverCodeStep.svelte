<!-- 以還原碼重設密碼，步驟 1：輸入還原碼（畫布 A30；還原碼不正確時是 A55）。 -->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import TextField from '#lib/ui/TextField.svelte';
  import AuthLayout from './AuthLayout.svelte';

  type Props = {
    path: string;
    busy?: boolean;
    error?: string;
    onsubmit: (code: string) => void;
    oncancel: () => void;
  };

  let { path, busy = false, error = '', onsubmit, oncancel }: Props = $props();

  let code = $state('');
  const uid = $props.id();
  const fieldId = `recovery-code-${uid}`;

  $effect(() => {
    // 畫面出現、或驗證失敗後，把游標放進欄位
    if (!busy) document.getElementById(fieldId)?.focus();
  });

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy || !code.trim()) return;
    onsubmit(code.trim());
  }
</script>

<AuthLayout width={440}>
  <div class="auth-head">
    <span class="auth-over">{t('recover.step', { current: 1, total: 2 })}</span>
    <h1 class="auth-title">{t('recover.code.title')}</h1>
    <p class="auth-cap">{t('recover.code.help')}</p>
  </div>
  <form class="auth-form" onsubmit={submit}>
    <TextField
      id={fieldId}
      class="code-field"
      label={t('recoveryCode.label')}
      bind:value={code}
      hint={t('recover.code.hint')}
      {error}
      disabled={busy}
      autocomplete="off"
      autocapitalize="characters"
      spellcheck="false"
    />
    <div class="auth-actions">
      {#if busy}
        <Loader inline size="sm" label={t('recover.code.verifying')} />
      {:else}
        <Button variant="ghost" onclick={oncancel}>{t('auth.backToLogin')}</Button>
        <span class="spacer"></span>
        <Button variant="primary" type="submit" disabled={!code.trim()}>
          {t('recover.code.submit')}
        </Button>
      {/if}
    </div>
  </form>
  <div class="auth-location">
    <span class="auth-cap">{t('auth.location')}</span>
    <div class="auth-mono">{path}</div>
  </div>
</AuthLayout>

<style>
  :global(.code-field .tn-input) {
    font-family: var(--font-mono);
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }
</style>
