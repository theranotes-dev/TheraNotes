<!--
  保存還原碼的整頁畫面。
  - created：第一次拿到還原碼（首次設定，或舊資料庫第一次用 2.0 登入），畫布 A25。
  - reset：以還原碼重設密碼後換發的新還原碼，畫布 A31。
-->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import AuthLayout from './AuthLayout.svelte';
  import RecoveryCodePanel from './RecoveryCodePanel.svelte';
  import type { RecoveryCodeInfo } from './recoveryCode.ts';

  type Props = {
    info: RecoveryCodeInfo;
    variant: 'created' | 'reset';
    /** 接在首次設定之後時，上方顯示三個步驟都已完成，後面還有自動備份 */
    afterSetup?: boolean;
    ondone: () => void;
  };

  let { info, variant, afterSetup = false, ondone }: Props = $props();

  let saved = $state(false);
  // 前一個畫面的按鈕已消失，焦點從新的標題開始
  const focusTitle = (node: HTMLElement) => node.focus({ preventScroll: true });
</script>

<AuthLayout step={afterSetup ? 4 : undefined}>
  <div class="auth-head">
    {#if variant === 'created'}
      <h1 class="auth-title" tabindex="-1" {@attach focusTitle}>{t('recoveryCode.save.title')}</h1>
      <p class="auth-cap">{t('recoveryCode.save.help')}</p>
    {:else}
      <h1 class="auth-title" tabindex="-1" {@attach focusTitle}>
        {t('recoveryCode.saveNew.title')}
      </h1>
      <p class="auth-cap">{t('recoveryCode.saveNew.help.passwordChanged')}</p>
    {/if}
  </div>
  <RecoveryCodePanel {info} bind:saved />
  <div class="auth-actions">
    <span class="spacer"></span>
    <Button variant="primary" disabled={!saved} onclick={ondone}>
      {#if variant === 'reset'}
        {t('common.done')}
      {:else}
        {t(afterSetup ? 'common.continue' : 'recoveryCode.start')}
      {/if}
    </Button>
  </div>
</AuthLayout>
