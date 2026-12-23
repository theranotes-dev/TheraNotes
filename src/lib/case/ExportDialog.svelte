<!--
  匯出諮商紀錄（畫布 A27、A45）：選擇紀錄、內容與格式，再選擇儲存位置。
  心理師札記預設不匯出。由刪除個案的視窗開啟時（beforeDelete），資料之後就不在了，
  所以預設選擇全部紀錄與札記。
  外層用 {#if} 掛載，每次開啟都是新的選擇。
-->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { invoke } from '@tauri-apps/api/core';
  import { save } from '@tauri-apps/plugin-dialog';

  import './case.css';
  import Notice from '#lib/auth/Notice.svelte';
  import { formatYmd } from '#lib/i18n/format.ts';
  import { getLocale, plural, t } from '#lib/i18n/index.svelte.ts';
  import { withoutClosing } from '#lib/shell/closeGuard.ts';
  import type { Case, Session } from '#lib/types.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import DateField from '#lib/ui/DateField.svelte';
  import { firstInvalidDate } from '#lib/ui/dateGrid.ts';
  import Dialog from '#lib/ui/Dialog.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import { newestFirst } from './caseView.ts';
  import {
    dateRange,
    EXPORT_FORMATS,
    exportErrorText,
    exportFileName,
    formatOf,
    idsBetween,
    RECENT_COUNT,
    recentIds,
    sameIds,
    titleOf,
    type ExportFormat
  } from './exportRecords.ts';

  type Props = {
    item: Pick<Case, 'id' | 'client_id' | 'name'>;
    sessions: Session[];
    /** 刪除個案前的留存 */
    beforeDelete?: boolean;
    /** 一開始只選這幾筆；沒有時選最近幾次 */
    initialIds?: number[] | null;
    onclose: () => void;
    /** 匯出完成：筆數與檔案的位置 */
    onexported: (count: number, path: string) => void;
  };
  let {
    item,
    sessions,
    beforeDelete = false,
    initialIds = null,
    onclose,
    onexported
  }: Props = $props();

  let open = $state(true);
  const uid = $props.id();
  let form = $state<HTMLFormElement>();

  let rows = $derived(newestFirst(sessions));
  let allIds = $derived(sessions.map((session) => session.id));
  let latestIds = $derived(recentIds(sessions));

  // 開啟時的選擇；之後由使用者決定，外層重新讀取紀錄也不改變
  const selected = new SvelteSet<number>(
    untrack(() => initialIds ?? (beforeDelete ? allIds : latestIds))
  );
  let ranged = $state(false);
  let from = $state('');
  let to = $state('');
  let includeCase = $state(true);
  let includePrivate = $state(untrack(() => beforeDelete));
  let format = $state<ExportFormat>('docx');
  let busy = $state(false);
  let failed = $state('');

  let chosen = $derived(sessions.filter((session) => selected.has(session.id)));
  let allChosen = $derived(!ranged && allIds.length > 0 && sameIds(selected, allIds));
  // 總共不到三筆時與「全選」相同，只標示「全選」
  let recentChosen = $derived(!ranged && !allChosen && sameIds(selected, latestIds));
  let reversed = $derived(ranged && from !== '' && to !== '' && from > to);

  function select(ids: number[]) {
    selected.clear();
    for (const id of ids) selected.add(id);
  }

  /** 再按一次已選的按鈕時清空，方便只挑其中幾筆 */
  function choose(ids: number[], chosenNow: boolean) {
    ranged = false;
    select(chosenNow ? [] : ids);
  }

  /** 自訂範圍由目前選擇的紀錄帶入起日與迄日 */
  function chooseRange() {
    if (ranged) return;
    ({ from, to } = dateRange(chosen.length > 0 ? chosen : sessions));
    ranged = true;
    applyRange();
  }

  function applyRange() {
    select(idsBetween(sessions, from, to));
  }

  function toggle(id: number, checked: boolean) {
    if (checked) selected.add(id);
    else selected.delete(id);
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy || chosen.length === 0) return;
    const invalid = firstInvalidDate(form);
    if (invalid) {
      invalid.focus();
      return;
    }
    const submitter = event.submitter;
    busy = true;
    failed = '';
    // 先記下選擇，選儲存位置的期間不再改變
    const request = {
      case_id: item.id,
      session_ids: chosen.map((session) => session.id),
      include_case_info: includeCase,
      include_private_notes: includePrivate,
      // 隱藏的欄位也有資料，刪除個案後就找不回來
      include_hidden_fields: beforeDelete,
      // 檔案裡固定的文字用目前的介面語言，寫的內容不翻譯
      locale: getLocale()
    };
    const chosenFormat = format;
    try {
      const path = await save({
        defaultPath: exportFileName(item, chosen, chosenFormat),
        filters: [{ name: t(`export.fileType.${chosenFormat}`), extensions: [chosenFormat] }]
      });
      if (!path) return;
      const count = await withoutClosing(() =>
        invoke<number>('export_sessions', {
          request: { ...request, format: formatOf(path, chosenFormat), output_path: path }
        })
      );
      open = false;
      onexported(count, path);
      onclose();
    } catch (error) {
      console.error('匯出紀錄失敗:', error);
      failed = exportErrorText(error);
    } finally {
      busy = false;
      // 按鈕停用時會失去焦點；仍留在視窗時還給它，鍵盤才能接著操作
      await tick();
      if (open && document.activeElement === document.body) submitter?.focus();
    }
  }
</script>

<Dialog
  bind:open
  title={t('export.title')}
  width={520}
  closeOnBackdrop={false}
  dismissible={!busy}
  {onclose}
>
  <form id="export-{uid}" class="cp-col form" bind:this={form} onsubmit={submit} novalidate>
    <p class="cp-row who">
      <span>{item.name}</span>
      <span class="cp-mono">{item.client_id}</span>
      <span aria-hidden="true">·</span>
      <span>{plural('export.total', sessions.length)}</span>
    </p>

    <div class="cp-row chips" role="group" aria-labelledby="records-{uid}">
      <span class="cp-lbl cp-sp" id="records-{uid}">{t('export.records')}</span>
      <button
        type="button"
        class="chip"
        aria-pressed={allChosen}
        onclick={() => choose(allIds, allChosen)}
      >
        {t('export.all')}
      </button>
      <button
        type="button"
        class="chip"
        aria-pressed={recentChosen}
        onclick={() => choose(latestIds, recentChosen)}
      >
        {t('export.recent', { count: RECENT_COUNT })}
      </button>
      <button type="button" class="chip" aria-pressed={ranged} onclick={chooseRange}>
        {t('export.range')}
      </button>
    </div>

    {#if ranged}
      <div class="cp-row dates">
        <DateField label={t('export.from')} bind:value={from} onchange={applyRange} />
        <DateField
          label={t('export.to')}
          bind:value={to}
          error={reversed ? t('export.reversed') : undefined}
          onchange={applyRange}
        />
      </div>
    {/if}

    {#if rows.length === 0}
      <p class="empty">{t('export.empty')}</p>
    {:else}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (可捲動的清單要能用鍵盤捲動) -->
      <div class="records" role="group" aria-label={t('case.tab.records')} tabindex="0">
        {#each rows as session (session.id)}
          <label class="tn-check record">
            <input
              type="checkbox"
              checked={selected.has(session.id)}
              onchange={(event) => toggle(session.id, event.currentTarget.checked)}
            />
            <span class="name">{titleOf(session)}</span>
            <span class="cp-mono">{formatYmd(session.session_date)}</span>
          </label>
        {/each}
      </div>
    {/if}

    <div class="cp-col content" role="group" aria-labelledby="content-{uid}">
      <span class="cp-lbl" id="content-{uid}">{t('export.content')}</span>
      <label class="tn-check">
        <input type="checkbox" bind:checked={includeCase} />{t('export.caseInfo')}
      </label>
      <label class="tn-check">
        <input type="checkbox" bind:checked={includePrivate} />{t('export.privateNotes')}
      </label>
    </div>

    <div class="cp-row">
      <span class="cp-lbl cp-sp" id="format-{uid}">{t('export.format')}</span>
      <div class="cp-seg" role="group" aria-labelledby="format-{uid}">
        {#each EXPORT_FORMATS as option (option)}
          <button type="button" aria-pressed={format === option} onclick={() => (format = option)}>
            {t(`export.format.${option}`)}
          </button>
        {/each}
      </div>
    </div>

    <Notice tone="warning">{t('export.warning')}</Notice>
    {#if failed}
      <Alert tone="danger" title={t('export.failed')}>{failed}</Alert>
    {/if}
  </form>

  {#snippet actions()}
    <div class="cp-cap cp-sp status">
      {#if busy}
        <Loader inline size="sm" label={t('export.progress')} />
      {:else}
        <span aria-live="polite">
          {t('export.selected', { count: chosen.length, total: sessions.length })}
        </span>
      {/if}
    </div>
    <Button
      disabled={busy}
      onclick={() => {
        open = false;
        onclose();
      }}
    >
      {t('common.cancel')}
    </Button>
    <Button
      type="submit"
      form="export-{uid}"
      variant="primary"
      disabled={busy || chosen.length === 0}
    >
      {t('export.confirm')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .form {
    gap: 12px;
  }
  .who {
    gap: 0 1em;
    flex-wrap: wrap;
    overflow-wrap: anywhere;
  }
  .chips {
    gap: 6px;
    flex-wrap: wrap;
  }
  /* 與個案清單的狀態篩選相同（畫布的 .chip） */
  .chip {
    font: inherit;
    font-size: 13px;
    font-weight: 500;
    line-height: 26px;
    padding: 0 12px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--line-strong);
    background: var(--surface);
    color: var(--ink);
    cursor: pointer;
    white-space: nowrap;
  }
  .chip[aria-pressed='true'] {
    background: var(--ink);
    border-color: var(--ink);
    color: var(--bg);
  }
  .dates {
    gap: 8px;
    align-items: flex-start;
  }
  .dates > :global(*) {
    flex: 1;
    min-width: 0;
  }
  .records {
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    /* 約六列；更多時捲動，按鈕才不會被推出畫面 */
    max-height: 232px;
    overflow: auto;
  }
  .record {
    display: flex;
    padding: 8px 12px;
  }
  .record + .record {
    border-top: 1px solid var(--line);
  }
  .record input {
    flex: none;
  }
  .form .tn-check {
    font-size: 14px;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .content {
    gap: 8px;
    align-items: flex-start;
  }
  .empty {
    color: var(--ink-muted);
  }
  .form :global(.tn-alert) {
    max-width: none;
  }
  .status {
    display: flex;
    align-items: center;
  }
</style>
