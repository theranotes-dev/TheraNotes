<!-- 登入解鎖（畫布 A8）。 -->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import AuthLayout from './AuthLayout.svelte';
  import PasswordField from './PasswordField.svelte';

  type Props = {
    /** 資料庫檔案的完整路徑 */
    path: string;
    busy?: boolean;
    error?: string;
    /** 資料庫有還原資料時才顯示「忘記密碼」 */
    onforgot?: () => void;
    /** 無法登入時才提供「由備份還原」：檔案可能損毀，或剛還原了密碼不同的備份 */
    onrestore?: () => void;
    onsubmit: (password: string) => void;
    onchangelocation: () => void;
  };

  let {
    path,
    busy = false,
    error = '',
    onforgot,
    onrestore,
    onsubmit,
    onchangelocation
  }: Props = $props();

  let password = $state('');
  let field = $state<PasswordField>();

  // 密碼不正確時把游標放回欄位並選取，方便直接重打
  $effect(() => {
    if (error && !busy) field?.focus();
  });

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy || !password) return;
    onsubmit(password);
  }
</script>

<AuthLayout width={400} roomy>
  <div class="auth-head auth-head-center">
    <img src="/logo.png" width="56" height="56" alt="" />
    <h1 class="auth-title">TheraNotes</h1>
    <p class="auth-cap">{t('auth.login.subtitle')}</p>
  </div>
  <form class="auth-form" onsubmit={submit}>
    <PasswordField
      bind:this={field}
      bind:value={password}
      label={t('auth.login.password')}
      toggle
      focusOnMount
      disabled={busy}
      {error}
    />
    {#if busy}
      <div class="waiting"><Loader inline size="sm" label={t('auth.login.unlocking')} /></div>
    {:else}
      <Button variant="primary" type="submit" class="unlock" disabled={!password}>
        {t('auth.login.submit')}
      </Button>
    {/if}
  </form>
  {#if onforgot}
    <Button variant="ghost" class="auth-link forgot" disabled={busy} onclick={onforgot}>
      {t('auth.login.forgot')}
    </Button>
  {/if}
  {#if onrestore}
    <Button variant="ghost" class="auth-link forgot" disabled={busy} onclick={onrestore}>
      {t('notFound.restore')}
    </Button>
  {/if}
  <div class="auth-location">
    <div class="auth-location-head auth-cap">
      <span>{t('auth.location')}</span>
      <span class="spacer"></span>
      <Button variant="ghost" class="auth-link" disabled={busy} onclick={onchangelocation}>
        {t('auth.location.change')}
      </Button>
    </div>
    <div class="auth-mono">{path}</div>
  </div>
</AuthLayout>

<style>
  .spacer {
    flex: 1;
  }
  .waiting {
    display: flex;
    justify-content: center;
    align-items: center;
    height: 44px;
  }
  :global(.tn-btn.unlock) {
    height: 44px;
    justify-content: center;
  }
  :global(.tn-btn.forgot) {
    align-self: center;
  }
</style>
