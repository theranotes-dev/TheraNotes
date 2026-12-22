<!-- 找不到資料庫（畫布 A23）。 -->
<script lang="ts">
  import { formatDateTime } from '#lib/i18n/format.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import AuthLayout from './AuthLayout.svelte';

  type Props = {
    path: string;
    /** 預設的資料夾裡另有資料庫（畫布沒有這一塊） */
    fallback?: { path: string; modified: string | null } | null;
    onusefallback?: () => void;
    error?: string;
    onretry: () => void;
    onchoose: () => void;
    onrestore: () => void;
  };

  let { path, fallback, onusefallback, error = '', onretry, onchoose, onrestore }: Props = $props();
</script>

<AuthLayout>
  <div class="auth-head head">
    <svg class="warning" viewBox="0 0 24 24" aria-hidden="true">
      <path d="M12 4l9 16H3zM12 10v4M12 17h.01" />
    </svg>
    <h1 class="auth-title">{t('notFound.title')}</h1>
    <p class="auth-cap">{t('notFound.help')}</p>
  </div>
  <div class="original">
    <span class="auth-cap">{t('notFound.original')}</span>
    <span class="auth-mono path">{path}</span>
  </div>
  <div class="choices">
    <Button variant="primary" class="retry" onclick={onretry}>{t('notFound.retry')}</Button>
    <Button onclick={onchoose}>{t('auth.chooseLocation')}</Button>
    <Button onclick={onrestore}>{t('notFound.restore')}</Button>
  </div>
  {#if fallback}
    <div class="original">
      <span>{t('notFound.fallback')}</span>
      <span class="auth-mono path">{fallback.path}</span>
      {#if fallback.modified}
        <span class="auth-cap">
          {t('notFound.fallback.modified', { time: formatDateTime(fallback.modified) })}
        </span>
      {/if}
      <span class="auth-cap">{t('notFound.fallback.help')}</span>
      {#if error}
        <Alert tone="danger" title={t('openFile.failed')}>{error}</Alert>
      {/if}
      <Button class="use" onclick={onusefallback}>{t('openFile.ask.submit')}</Button>
    </div>
  {/if}
  <p class="auth-cap note">{t('notFound.note')}</p>
</AuthLayout>

<style>
  .head {
    gap: 6px;
  }
  .warning {
    width: 24px;
    height: 24px;
    fill: none;
    stroke: var(--warning);
    stroke-width: 1.75;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .original {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px 14px;
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
  }
  .original :global(.tn-btn.use) {
    margin-top: 6px;
    justify-content: center;
  }
  .path {
    color: var(--ink);
  }
  .choices {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .choices :global(.tn-btn) {
    justify-content: center;
  }
  .choices :global(.tn-btn.retry) {
    height: 44px;
  }
  .note {
    margin-top: 6px;
  }
</style>
