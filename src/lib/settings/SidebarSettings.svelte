<!--
  設定「側欄」（畫布 A17）：側欄區塊的上下順序與是否顯示、最近開啟的筆數、個案名稱的顯示方式、
  「個案」旁的數字。設定跟著資料庫。
  畫布上的「鎖定程式時清除最近開啟」要等程式有鎖定功能才放。
-->
<script lang="ts">
  import { tick } from 'svelte';
  import { errorText } from '#lib/errors.ts';
  import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';
  import {
    moveTo,
    RECENT_COUNTS,
    reorderBlocks,
    saveSidebarSettings,
    sidebar,
    SIDEBAR_NAMES,
    sidebarSettings,
    type SidebarSettings
  } from '#lib/shell/sidebarData.svelte.ts';
  import { arrangeBlocks, type SidebarBlock } from '#lib/shell/sidebarLayout.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import '#lib/case/case.css';
  import SettingRow from './SettingRow.svelte';
  import SettingsPane from './SettingsPane.svelte';

  const uid = $props.id();
  let failed = $state('');
  /** 用鍵盤移動後，報讀新的位置 */
  let announcement = $state('');

  let blocks = $derived(arrangeBlocks(sidebarSettings.order, sidebar.groups));

  function blockName(block: SidebarBlock): string {
    if (block.kind === 'pinned') return t('sidebar.pinned');
    if (block.kind === 'recent') return t('sidebar.recent');
    return block.group.name;
  }

  function blockCaption(block: SidebarBlock): string {
    if (block.kind === 'pinned') {
      return t('settings.sidebar.caseCount', { count: sidebar.pinned.length });
    }
    if (block.kind === 'recent') return t('settings.sidebar.recentAuto');
    return t('settings.sidebar.groupCaption', { count: block.group.members.length });
  }

  async function save(changes: Partial<SidebarSettings>): Promise<boolean> {
    failed = '';
    try {
      await saveSidebarSettings(changes);
      return true;
    } catch (error) {
      console.error('儲存側欄設定失敗:', error);
      failed = errorText(error);
      return false;
    }
  }

  // 存不了時把開關撥回原本的位置
  async function toggleShown(input: HTMLInputElement, block: SidebarBlock) {
    const hidden = sidebarSettings.hidden.filter((key) => key !== block.key);
    if (!(await save({ hidden: input.checked ? hidden : [...hidden, block.key] }))) {
      input.checked = !sidebarSettings.hidden.includes(block.key);
    }
  }

  async function toggleCounts(input: HTMLInputElement) {
    if (!(await save({ showCounts: input.checked }))) input.checked = sidebarSettings.showCounts;
  }

  async function reorder(keys: string[]) {
    failed = '';
    try {
      await reorderBlocks(keys);
    } catch (error) {
      console.error('調整側欄區塊順序失敗:', error);
      failed = errorText(error);
    }
  }

  // --- 拖曳排序 ---
  // 用指標事件自己做：Tauri 在 Windows 上會攔下瀏覽器內建的拖放。握把也可以用上下鍵移動。
  let dragKey = $state<string | null>(null);
  /** 放開後會插入的位置（不含被拖曳的區塊），null 表示還沒移動 */
  let dropIndex = $state<number | null>(null);
  let listEl = $state<HTMLElement | null>(null);

  let others = $derived(blocks.filter((block) => block.key !== dragKey));

  function onGripDown(event: PointerEvent, block: SidebarBlock) {
    if (event.button !== 0) return;
    event.preventDefault();
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    dragKey = block.key;
    dropIndex = null;
  }

  function onGripMove(event: PointerEvent) {
    if (dragKey === null || !listEl) return;
    let index = 0;
    for (const block of others) {
      const row = listEl.querySelector<HTMLElement>(`[data-block="${block.key}"]`);
      if (!row) continue;
      const box = row.getBoundingClientRect();
      if (event.clientY > box.top + box.height / 2) index += 1;
    }
    dropIndex = index;
  }

  function onGripUp() {
    if (dragKey === null) return;
    const keys = blocks.map((block) => block.key);
    const next = dropIndex === null ? keys : moveTo(keys, dragKey, dropIndex);
    dragKey = null;
    dropIndex = null;
    if (next.join() !== keys.join()) void reorder(next);
  }

  function onGripCancel() {
    dragKey = null;
    dropIndex = null;
  }

  async function onGripKeydown(event: KeyboardEvent, block: SidebarBlock, index: number) {
    const step = event.key === 'ArrowUp' ? -1 : event.key === 'ArrowDown' ? 1 : 0;
    if (!step) return;
    event.preventDefault();
    const target = index + step;
    if (target < 0 || target >= blocks.length) return;
    await reorder(
      moveTo(
        blocks.map((item) => item.key),
        block.key,
        target
      )
    );
    await tick();
    listEl?.querySelector<HTMLElement>(`[data-block="${block.key}"] .grip`)?.focus();
    const at = blocks.findIndex((item) => item.key === block.key);
    if (at >= 0) {
      announcement = t('settings.sidebar.moved', {
        name: blockName(block),
        position: at + 1,
        total: blocks.length
      });
    }
  }

  function dropsBefore(block: SidebarBlock): boolean {
    return dragKey !== null && dropIndex !== null && others[dropIndex]?.key === block.key;
  }

  /** 拖曳到最後時，插入線畫在這個區塊下方 */
  let dropsAfter = $derived(
    dragKey !== null && dropIndex !== null && dropIndex >= others.length && others.length > 0
      ? others[others.length - 1].key
      : null
  );
</script>

<div class="cp-col set-page">
  {#if failed}
    <Alert tone="danger" title={t('settings.failed')} onclose={() => (failed = '')}>
      {failed}
    </Alert>
  {/if}

  <SettingsPane title={t('settings.sidebar.blocks')} hint={t('settings.sidebar.blocks.help')}>
    <div class="blocks" role="list" bind:this={listEl}>
      {#each blocks as block, index (block.key)}
        <div
          class="block"
          class:dragging={dragKey === block.key}
          class:drop-before={dropsBefore(block)}
          class:drop-after={dropsAfter === block.key}
          role="listitem"
          data-block={block.key}
        >
          <button
            type="button"
            class="grip"
            aria-label={t('settings.sidebar.move', { name: blockName(block) })}
            aria-describedby="move-help-{uid}"
            title={t('sidebar.group.drag')}
            onpointerdown={(event) => onGripDown(event, block)}
            onpointermove={onGripMove}
            onpointerup={onGripUp}
            onpointercancel={onGripCancel}
            onkeydown={(event) => void onGripKeydown(event, block, index)}
          >
            <svg class="i" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M9 6h.01M15 6h.01M9 12h.01M15 12h.01M9 18h.01M15 18h.01" />
            </svg>
          </button>
          <div class="cp-col text">
            <span class="name">{blockName(block)}</span>
            <span class="cp-cap">{blockCaption(block)}</span>
          </div>
          <label class="tn-check tn-switch">
            <input
              type="checkbox"
              checked={!sidebarSettings.hidden.includes(block.key)}
              aria-label={t('settings.sidebar.show', { name: blockName(block) })}
              onchange={(event) => void toggleShown(event.currentTarget, block)}
            />
          </label>
        </div>
      {/each}
    </div>
    <span id="move-help-{uid}" class="sr-only">{t('settings.sidebar.moveHelp')}</span>
    <span class="sr-only" role="status" aria-live="polite">{announcement}</span>
  </SettingsPane>

  <SettingsPane title={t('sidebar.recent')}>
    <SettingRow label={t('settings.sidebar.recentCount')} labelId="recent-count-{uid}">
      <div class="cp-seg" role="group" aria-labelledby="recent-count-{uid}">
        {#each RECENT_COUNTS as count (count)}
          <button
            type="button"
            aria-pressed={sidebarSettings.recentCount === count}
            onclick={() => void save({ recentCount: count })}
          >
            {count}
          </button>
        {/each}
      </div>
    </SettingRow>
  </SettingsPane>

  <SettingsPane title={t('settings.sidebar.display')}>
    <SettingRow
      label={t('settings.sidebar.names')}
      hint={t('settings.sidebar.names.help')}
      labelId="names-{uid}"
    >
      <div class="cp-seg" role="group" aria-labelledby="names-{uid}">
        {#each SIDEBAR_NAMES as names (names)}
          <button
            type="button"
            aria-pressed={sidebarSettings.names === names}
            onclick={() => void save({ names })}
          >
            {t(`settings.sidebar.names.${names}` as MessageKey)}
          </button>
        {/each}
      </div>
    </SettingRow>
    <label class="tn-check tn-switch set-row switch">
      <span class="cp-col">
        <span>{t('settings.sidebar.counts')}</span>
        <span class="cp-cap">{t('settings.sidebar.counts.help')}</span>
      </span>
      <input
        type="checkbox"
        checked={sidebarSettings.showCounts}
        onchange={(event) => void toggleCounts(event.currentTarget)}
      />
    </label>
  </SettingsPane>
</div>

<style>
  .set-page {
    gap: 16px;
  }
  .switch {
    justify-content: space-between;
    font-size: 14px;
  }
  /* 區塊清單（畫布 A17：外框、列與列之間的分隔線） */
  .blocks {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    overflow: hidden;
  }
  .block {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
  }
  .block + .block {
    border-top: 1px solid var(--line);
  }
  .block.dragging {
    opacity: 0.45;
  }
  /* 拖曳時的插入線；清單有外框且 overflow: hidden，第一列上方與最後一列下方要畫在框內 */
  .block.drop-before::before,
  .block.drop-after::after {
    content: '';
    position: absolute;
    left: 8px;
    right: 8px;
    top: -1px;
    height: 2px;
    border-radius: 1px;
    background: var(--brand-strong);
  }
  .block:first-child.drop-before::before {
    top: 2px;
  }
  .block.drop-after::after {
    top: auto;
    bottom: 2px;
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .name {
    font-size: 14px;
  }
  .grip {
    display: grid;
    place-items: center;
    width: 24px;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-sm, 6px);
    background: transparent;
    color: var(--ink-muted);
    cursor: grab;
    touch-action: none;
  }
  .grip:hover,
  .grip:focus-visible {
    background: var(--surface-hover);
    color: var(--ink);
  }
  .dragging .grip {
    cursor: grabbing;
  }
  .i {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.4;
    stroke-linecap: round;
  }
</style>
