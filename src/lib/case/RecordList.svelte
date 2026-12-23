<!--
  紀錄清單（畫布 A1 的時間軸、A6 對照欄的紀錄）：由新到舊，一次展開一筆，其餘只顯示摘要。
  onedit、ondelete、onexport 有給才有對應的按鈕與右鍵選單（對照欄只能看）。
-->
<script lang="ts">
  import './case.css';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { tick } from 'svelte';
  import { excerpt } from '#lib/today/schedule.ts';
  import type { Session } from '#lib/types.ts';
  import { parseHashTags } from '#lib/utils/tagUtils.ts';
  import DeleteButton from '#lib/ui/DeleteButton.svelte';
  import { contextMenu, type MenuContent, type MenuEntry } from '#lib/ui/menu.svelte.ts';
  import { sessionStamp } from './caseView.ts';

  type Props = {
    sessions: Session[];
    /** 一開始展開哪一筆；預設第一筆 */
    initialOpen?: number | null;
    compact?: boolean;
    onedit?: (session: Session) => void;
    ondelete?: (session: Session) => void;
    /** 只匯出這一筆（右鍵選單） */
    onexport?: (session: Session) => void;
  };
  let { sessions, initialOpen, compact = false, onedit, ondelete, onexport }: Props = $props();

  // svelte-ignore state_referenced_locally
  let openId = $state<number | null>(
    initialOpen === undefined ? (sessions[0]?.id ?? null) : initialOpen
  );
  const uid = $props.id();
  const titleOf = (session: Session) => session.title?.trim() || t('case.records.untitled');

  /** 右鍵選單（畫布 A109）；只能看的清單沒有 */
  function recordMenu(session: Session): MenuContent | null {
    if (!onedit) return null;
    const open = openId === session.id;
    const items: MenuEntry[] = [
      { label: t('recordMenu.edit'), run: () => onedit(session) },
      {
        label: t(open ? 'recordMenu.collapse' : 'recordMenu.expand'),
        run: () => (openId = open ? null : session.id)
      }
    ];
    if (onexport)
      items.push('separator', { label: t('recordMenu.export'), run: () => onexport(session) });
    if (ondelete) {
      items.push('separator', {
        label: t('recordMenu.delete'),
        danger: true,
        run: () => ondelete(session)
      });
    }
    return { heading: titleOf(session), items };
  }

  /** 展開指定的紀錄並捲到看得見的位置（從搜尋結果過來時） */
  export async function reveal(id: number) {
    if (!sessions.some((session) => session.id === id)) return;
    openId = id;
    await tick();
    const toggle = document.querySelector<HTMLElement>(`[aria-controls="record-${uid}-${id}"]`);
    toggle?.focus({ preventScroll: true });
    toggle?.closest('article')?.scrollIntoView?.({ block: 'start' });
  }
</script>

{#each sessions as session (session.id)}
  {@const open = openId === session.id}
  {@const bodyId = `record-${uid}-${session.id}`}
  {@const tags = parseHashTags(session.session_tags ?? '')}
  <article class="cp-note cp-col" class:open oncontextmenu={contextMenu(() => recordMenu(session))}>
    <div class="cp-row head">
      <button
        type="button"
        class="toggle"
        aria-expanded={open ? 'true' : 'false'}
        aria-controls={bodyId}
        onclick={() => (openId = open ? null : session.id)}
      >
        {#if compact}
          <b>{titleOf(session)}</b>
        {:else}
          <h2 class="cp-t3 title">{titleOf(session)}</h2>
        {/if}
        <span class="cp-mono">{sessionStamp(session)}</span>
      </button>
      {#if open && onedit}
        <button type="button" class="tn-btn tn-btn-ghost small" onclick={() => onedit(session)}>
          {t('case.records.edit')}
        </button>
      {/if}
      {#if open && ondelete}
        <DeleteButton
          quiet
          label={t('case.records.delete', { title: titleOf(session) })}
          onclick={() => ondelete(session)}
        />
      {/if}
    </div>
    <div id={bodyId} class="cp-col body">
      {#if open}
        {#if session.notes?.trim()}
          {#if !compact}<div class="cp-over">{t('case.records.notes')}</div>{/if}
          <p class="text">{session.notes.trim()}</p>
        {/if}
        {#if session.psychologist_notes?.trim()}
          <div class="cp-over">{t('case.records.psychologist')}</div>
          <p class={compact ? 'cp-cap' : 'text'}>{session.psychologist_notes.trim()}</p>
        {/if}
        {#if !session.notes?.trim() && !session.psychologist_notes?.trim()}
          <p class="cp-cap">{t('case.records.noContent')}</p>
        {/if}
      {:else if excerpt(session.notes)}
        <p class="cp-cap cp-clamp">{excerpt(session.notes)}</p>
      {/if}
      {#if tags.length > 0}
        <div class="cp-row tags">
          {#each tags as tag (tag)}<span class="tn-tag">#{tag}</span>{/each}
        </div>
      {/if}
    </div>
  </article>
{/each}

<style>
  .head {
    min-height: 28px;
  }
  .open .head {
    min-height: 44px;
  }
  .toggle {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 12px;
    flex: 1;
    min-width: 0;
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .toggle:focus-visible {
    outline: 2px solid var(--brand);
    outline-offset: 4px;
    border-radius: var(--radius-sm);
  }
  .toggle b {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .title {
    min-width: 0;
    overflow-wrap: anywhere;
    font-size: 16px;
  }
  .small {
    height: 28px;
    padding: 0 8px;
  }
  .body {
    gap: 8px;
  }
  /* 紀錄內文字級（設定頁「外觀與語言」） */
  .text {
    font-size: calc(14px + var(--record-text-step, 0px));
  }
  .open .body {
    gap: 10px;
    margin-top: 10px;
  }
  .tags {
    flex-wrap: wrap;
    gap: 6px;
  }
  article {
    scroll-margin-top: 16px;
  }
  .body:empty {
    display: none;
  }
  article:not(.open) .body {
    margin-top: 4px;
  }
</style>
