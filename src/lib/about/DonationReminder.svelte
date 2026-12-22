<!--
  贊助提示（畫布 A40）。出現的時機沿用 1.x：晤談紀錄累積 20 筆後，右下角出現一次愛心按鈕，
  按下後開啟對話框，關閉後不再出現。寫紀錄與填表單時不顯示，以免蓋住畫面分心。
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { page } from '$app/state';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import LinkProblem from './LinkProblem.svelte';
  import { openLink, type LinkName } from './links.ts';

  /** 累積幾筆晤談紀錄後顯示 */
  const SESSIONS_BEFORE_PROMPT = 20;
  /** 寫紀錄、新增與編輯個案的頁面 */
  const WRITING_ROUTES = /\/(records\/|new$|edit$)/;

  /** 按鈕是否正顯示在畫面上，操作訊息要避開它 */
  let { shown = $bindable(false) }: { shown?: boolean } = $props();

  let due = $state(false);
  let open = $state(false);
  let failedLink = $state<LinkName | null>(null);

  let visible = $derived(due && !open && !WRITING_ROUTES.test(page.route.id ?? ''));
  $effect(() => {
    shown = visible;
  });

  onMount(async () => {
    try {
      if (await invoke<boolean>('get_donation_prompt_shown')) return;
      due = (await invoke<number>('get_total_session_count')) >= SESSIONS_BEFORE_PROMPT;
    } catch (error) {
      console.error('檢查贊助提示失敗:', error);
    }
  });

  // 按「關閉」由這裡關；按 Esc 或點背景時 Dialog 自己關掉後才通知
  function close() {
    open = false;
    void closed();
  }

  async function closed() {
    due = false;
    failedLink = null;
    try {
      await invoke('set_donation_prompt_shown');
    } catch (error) {
      // 沒記下來時，下次登入會再出現一次
      console.error('記錄贊助提示失敗:', error);
    }
  }

  async function follow(name: LinkName) {
    failedLink = null;
    try {
      await openLink(name, t('about.contributors.window'));
    } catch (error) {
      console.error('開啟連結失敗:', error);
      failedLink = name;
    }
  }
</script>

{#if visible}
  <button
    type="button"
    class="heart"
    aria-label={t('about.support.title')}
    title={t('about.support.title')}
    onclick={() => (open = true)}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path
        d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54z"
      />
    </svg>
  </button>
{/if}

<Dialog bind:open title={t('donation.title')} onclose={() => void closed()}>
  <div class="body">
    <p>{t('donation.body.1')}<br />{t('donation.body.2')}</p>
    <p class="note">{t('donation.contributors')}</p>
    <LinkProblem bind:name={failedLink} />
  </div>
  {#snippet actions()}
    <Button onclick={close}>{t('common.close')}</Button>
    <Button onclick={() => void follow('contributors')}>{t('about.contributors')}</Button>
    <Button variant="primary" onclick={() => void follow('sponsor')}>{t('about.sponsor')}</Button>
  {/snippet}
</Dialog>

<style>
  .heart {
    position: fixed;
    right: 24px;
    bottom: 24px;
    z-index: 40;
    width: 48px;
    height: 48px;
    display: grid;
    place-content: center;
    border: 0;
    border-radius: 50%;
    background: var(--brand);
    color: var(--on-brand, #fff);
    box-shadow: var(--shadow-md);
    cursor: pointer;
  }
  .heart:hover {
    background: var(--brand-strong);
  }
  .heart svg {
    width: 22px;
    height: 22px;
    fill: currentColor;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .body p {
    margin: 0;
  }
  .body .note {
    font-size: 13px;
    line-height: 1.45;
    color: var(--ink-muted);
  }
</style>
