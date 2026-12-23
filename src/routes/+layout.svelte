<script lang="ts">
  import '../app.css';
  // 設計系統：tokens 要先載入，元件樣式才讀得到變數
  import '#lib/design/tokens.css';
  import '#lib/design/theranotes.css';
  import '#lib/appearance/appearance.css';
  import { loadDisplay } from '#lib/appearance/display.svelte.ts';
  import { isAuthenticated } from '#lib/stores/authStore.ts';
  import AuthScreen from '#lib/auth/AuthScreen.svelte';
  import AppShell from '#lib/shell/AppShell.svelte';
  import ClosingBackup from '#lib/shell/ClosingBackup.svelte';
  import LegacyAttachmentMove from '#lib/shell/LegacyAttachmentMove.svelte';
  import OpenedFile from '#lib/shell/OpenedFile.svelte';
  import Shortcuts from '#lib/shell/Shortcuts.svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { moveLegacyDrafts } from '#lib/drafts.ts';
  import { getLocale } from '#lib/i18n/index.svelte.ts';
  import { isMac } from '#lib/shortcuts.ts';
  import MenuHost from '#lib/ui/MenuHost.svelte';
  import { onMount, type Snippet } from 'svelte';
  let { children }: { children: Snippet } = $props();

  // 登入後，把舊版留在 localStorage 的明文草稿移進加密資料庫並清除
  $effect(() => {
    if ($isAuthenticated) {
      void moveLegacyDrafts();
    }
  });

  // Mac 畫面最上方的選單列跟著介面語言
  $effect(() => {
    const zh = getLocale() !== 'en';
    if (isMac()) {
      invoke<void>('set_menu_language', { zh }).catch((error: unknown) => {
        console.error('切換選單語言失敗:', error);
      });
    }
  });

  onMount(() => {
    // 介面縮放、紀錄字級、減少動態效果（存在這台電腦，登入前就套用）
    loadDisplay();
  });
</script>

<!-- 升級後把 1.x 的附件移入資料庫 -->
{#if $isAuthenticated}
  <LegacyAttachmentMove />
{/if}

<ClosingBackup />

<!-- 從檔案總管或 Finder 開啟 .tndb 檔案 -->
<OpenedFile />

<!-- 鍵盤快捷鍵與 F1 的說明 -->
<Shortcuts />

<!-- 右鍵選單與按鈕打開的選單 -->
<MenuHost />

{#if $isAuthenticated}
  <AppShell>
    {@render children?.()}
  </AppShell>
{:else}
  <AuthScreen />
{/if}
