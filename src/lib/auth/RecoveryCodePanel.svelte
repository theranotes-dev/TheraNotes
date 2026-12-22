<!--
  還原碼本體：還原碼、複製／下載文字檔／列印、分開保存的提醒、「已保存」的勾選（畫布 A25、A31）。
  首次設定、以還原碼重設、修改密碼、重新產生還原碼都用這一塊。
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { errorText } from '#lib/errors.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import { holdScreen } from './authFlow.svelte.ts';
  import Notice from './Notice.svelte';
  import {
    copyRecoveryCode,
    downloadRecoveryCode,
    printRecoveryCode,
    type RecoveryCodeInfo
  } from './recoveryCode.ts';

  type Props = {
    info: RecoveryCodeInfo;
    /** 使用者是否已勾選「已將還原碼保存於安全的地方」 */
    saved?: boolean;
  };

  let { info, saved = $bindable(false) }: Props = $props();

  onMount(holdScreen);

  // text 是函式：切換語言時，已顯示的說明跟著換
  let status = $state<{ text: () => string; failed: boolean } | null>(null);
  let working = $state(false);

  let meta = $derived(
    t(info.kind === 'created' ? 'recoveryCode.meta.created' : 'recoveryCode.meta.updated', {
      path: info.path,
      date: info.date
    })
  );
  let dateLine = $derived(
    t(info.kind === 'created' ? 'recoveryCode.file.created' : 'recoveryCode.file.updated', {
      date: info.date
    })
  );

  async function run(
    action: () => Promise<(() => string) | null>,
    failure: (detail: string) => string
  ) {
    if (working) return;
    working = true;
    try {
      const text = await action();
      status = text ? { text, failed: false } : null;
    } catch (error) {
      console.error(error);
      status = { text: () => failure(errorText(error)), failed: true };
    } finally {
      working = false;
    }
  }

  const copy = () =>
    run(
      async () => {
        const seconds = await copyRecoveryCode(info.code);
        return () => t('recoveryCode.copied', { seconds });
      },
      () => t('recoveryCode.copyFailed')
    );
  const download = () =>
    run(
      async () => ((await downloadRecoveryCode(info)) ? () => t('recoveryCode.downloaded') : null),
      (detail) => t('recoveryCode.downloadFailed', { detail })
    );
  const print = () =>
    run(
      async () => {
        await printRecoveryCode();
        return null;
      },
      () => t('recoveryCode.printFailed')
    );
</script>

<div class="code-box">
  <span class="code" aria-label={t('recoveryCode.label')}>{info.code}</span>
  <span class="auth-cap meta">{meta}</span>
</div>
<div class="buttons">
  <Button disabled={working} onclick={copy}>{t('recoveryCode.copy')}</Button>
  <Button disabled={working} onclick={download}>{t('recoveryCode.download')}</Button>
  <Button disabled={working} onclick={print}>{t('recoveryCode.print')}</Button>
</div>
{#if status}
  <p class={['auth-cap', status.failed && 'failed']} role={status.failed ? 'alert' : 'status'}>
    {status.text()}
  </p>
{/if}
<Notice tone="warning">{t('recoveryCode.warning')}</Notice>
<label class="tn-check saved">
  <input type="checkbox" bind:checked={saved} />
  <span>{t('recoveryCode.confirmSaved')}</span>
</label>

<!-- 列印時只印這一塊，畫面上不顯示 -->
<div class="recovery-print" aria-hidden="true">
  <h1>{t('recoveryCode.file.title')}</h1>
  <p class="print-code">{info.code}</p>
  <p>{t('recoveryCode.file.database', { path: info.path })}</p>
  <p>{dateLine}</p>
  <p>{t('recoveryCode.save.help')}</p>
  <p>{t('recoveryCode.warning')}</p>
</div>

<style>
  .code-box {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 18px 16px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
  }
  .code {
    font-family: var(--font-mono);
    font-size: 19px;
    letter-spacing: 0.06em;
    color: var(--ink);
    white-space: nowrap;
    user-select: all;
  }
  .meta {
    text-align: center;
    word-break: break-all;
  }
  .buttons {
    display: flex;
    gap: 8px;
  }
  .buttons :global(.tn-btn) {
    flex: 1;
    justify-content: center;
  }
  .failed {
    color: var(--danger);
  }
  .saved {
    font-size: 14px;
  }
  .recovery-print {
    display: none;
  }

  @media print {
    :global(body *) {
      visibility: hidden !important;
    }
    .recovery-print,
    .recovery-print * {
      visibility: visible !important;
    }
    .recovery-print {
      display: block;
      position: fixed;
      inset: 0;
      padding: 24mm 20mm;
      background: #fff;
      color: #000;
      font-family: var(--font-sans);
      font-size: 12pt;
      line-height: 1.6;
    }
    .recovery-print h1 {
      margin: 0 0 12mm;
      font-size: 18pt;
    }
    .recovery-print p {
      margin: 0 0 3mm;
      color: #000;
    }
    .recovery-print .print-code {
      margin: 0 0 10mm;
      font-family: var(--font-mono);
      font-size: 20pt;
      letter-spacing: 0.06em;
    }
  }
</style>
