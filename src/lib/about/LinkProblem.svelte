<!-- 連結開不了時留在畫面上的說明，附上網址讓使用者自行開啟。 -->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import { linkUrl, type LinkName } from './links.ts';

  let { name = $bindable(null) }: { name?: LinkName | null } = $props();

  // 關於頁展開全文後，按下的連結可能離這裡很遠，要捲到看得見的位置
  function reveal(node: HTMLElement) {
    node.scrollIntoView?.({ block: 'nearest' });
  }
</script>

{#if name}
  <div {@attach reveal}>
    <Alert tone="danger" title={t('about.link.failed')} onclose={() => (name = null)}>
      <span>{t('about.link.failed.next')}</span>
      <span class="url">{linkUrl(name)}</span>
    </Alert>
  </div>
{/if}

<style>
  .url {
    font-family: var(--font-mono);
    font-size: 13px;
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
