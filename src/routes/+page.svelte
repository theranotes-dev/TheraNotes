<!--
  今日（畫布 A0）。骨架只有頁首與標題，今天的晤談、待補紀錄、本週與備份狀態在 #66 加入。
-->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import { formatDayHeading } from '#lib/i18n/format.ts';
  import { startNewCase } from '#lib/navigation.ts';

  const today = new Date();
</script>

<div class="screen">
  <header class="top">
    <span class="sp"></span>
    <button
      class="tn-expand"
      aria-label={t('cases.new')}
      title={t('cases.new')}
      onclick={startNewCase}
    >
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="2.25"
        stroke-linecap="round"
        aria-hidden="true"
      >
        <path d="M12 5v14M5 12h14" />
      </svg>
      <span class="tn-expand-label">{t('cases.new')}</span>
    </button>
  </header>
  <main class="content">
    <div class="title">
      <h1>{t('today.title')}</h1>
      <span class="date">{formatDayHeading(today)}</span>
    </div>
  </main>
</div>

<style>
  .screen {
    display: flex;
    flex-direction: column;
    min-height: 100%;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 64px;
    padding: 0 32px;
    border-bottom: 1px solid var(--line);
    flex: none;
  }
  .sp {
    flex: 1;
  }
  .content {
    padding: 28px 32px;
  }
  .title {
    display: flex;
    align-items: baseline;
    gap: 12px;
  }
  h1 {
    margin: 0;
    font: var(--text-h2);
  }
  .date {
    font-size: 15px;
    line-height: 1.45;
    color: var(--ink-muted);
  }
</style>
