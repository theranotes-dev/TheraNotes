<!-- 找不到資料庫（畫布 A23）。 -->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import AuthLayout from './AuthLayout.svelte';

  type Props = {
    path: string;
    onretry: () => void;
    onchoose: () => void;
    onrestore: () => void;
  };

  let { path, onretry, onchoose, onrestore }: Props = $props();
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
