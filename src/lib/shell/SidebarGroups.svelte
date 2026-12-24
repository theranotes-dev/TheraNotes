<!--
  側欄中間的個案捷徑（畫布 A1）：釘選、自訂群組、最近開啟。
  群組可以收合、重新命名、調整順序（拖曳右側的握把，或用「更多操作」的上移、下移）與刪除。
  個案可以拖進群組與釘選、調整順序或拖到側欄以外移出（caseDrag.svelte.ts），
  也可以用個案頁右上角的「更多操作」或右鍵選單。
  區塊的上下順序、哪些不顯示、最近開啟幾位、名稱怎麼顯示，依設定頁「側欄」（畫布 A17）。
-->
<script lang="ts">
  import { tick } from 'svelte';
  import { resolve } from '$app/paths';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import { caseMenu } from '#lib/case/caseActions.svelte.ts';
  import {
    contextMenu,
    isMenuOpen,
    toggleMenu,
    type MenuContent,
    type MenuEntry
  } from '#lib/ui/menu.svelte.ts';
  import { dismissProblem, showProblem, showToast } from '#lib/ui/toast.svelte.ts';
  import { isInputMethodKey } from '#lib/ui/composing.ts';
  import { keepFocus } from '#lib/ui/focus.ts';
  import { caseDrag, draggableCase, isDraggedFrom } from './caseDrag.svelte.ts';
  import { sameBlock, type DragSource } from './caseDrop.ts';
  import {
    createGroup,
    deleteGroup,
    GROUP_NAME_MAX,
    groupErrorText,
    renameGroup,
    reorderGroups,
    setCaseGroups,
    setGroupCollapsed,
    sidebar,
    sidebarSettings,
    type SidebarCase,
    type SidebarGroup
  } from './sidebarData.svelte.ts';
  import { arrangeBlocks, moveAmong, visibleBlocks } from './sidebarLayout.ts';

  type Props = {
    /** 是否顯示「新增群組」（還沒有個案時不顯示） */
    canAddGroup?: boolean;
  };
  let { canAddGroup = true }: Props = $props();

  // 釘選與最近開啟的收合狀態只跟這台電腦有關，記在本機
  const FOLD_KEY = 'theranotes.sidebar.folded';
  type Block = 'pinned' | 'recent';

  function readFolded(): Block[] {
    try {
      const saved: unknown = JSON.parse(localStorage.getItem(FOLD_KEY) ?? '[]');
      return Array.isArray(saved)
        ? saved.filter((item): item is Block => item === 'pinned' || item === 'recent')
        : [];
    } catch {
      return [];
    }
  }

  let folded = $state<Block[]>(readFolded());

  function toggleBlock(block: Block) {
    folded = folded.includes(block) ? folded.filter((own) => own !== block) : [...folded, block];
    try {
      localStorage.setItem(FOLD_KEY, JSON.stringify(folded));
    } catch {
      // 存不了就只在這次使用期間有效
    }
  }

  let pinnedOpen = $derived(!folded.includes('pinned'));
  let recentOpen = $derived(!folded.includes('recent'));
  let recent = $derived(sidebar.recent.slice(0, sidebarSettings.recentCount));

  // 區塊依設定排列，關閉的不顯示
  let blocks = $derived(arrangeBlocks(sidebarSettings.order, sidebar.groups));
  let shown = $derived(visibleBlocks(blocks, sidebarSettings.hidden));
  let visibleGroups = $derived(
    shown.flatMap((block) => (block.kind === 'group' ? [block.group] : []))
  );
  /** 「新增群組」接在哪個區塊之後：最後一個群組，沒有群組時是釘選（與預設的群組位置相同）；null 是最上面 */
  let addAfter = $derived.by(() => {
    let anchor = blocks.findIndex((block) => block.key === 'pinned');
    blocks.forEach((block, index) => {
      if (block.kind === 'group') anchor = index;
    });
    for (let index = anchor; index >= 0; index -= 1) {
      const key = blocks[index].key;
      if (shown.some((block) => block.key === key)) return key;
    }
    return null;
  });

  // --- 新增與重新命名 ---
  let adding = $state(false);
  let renamingId = $state<number | null>(null);
  let nameValue = $state('');
  let nameError = $state('');
  let nameInput = $state<HTMLInputElement | null>(null);
  let saving = false;

  async function startAdding() {
    renamingId = null;
    adding = true;
    nameValue = '';
    nameError = '';
    await tick();
    nameInput?.focus();
  }

  async function startRenaming(group: SidebarGroup) {
    adding = false;
    renamingId = group.id;
    nameValue = group.name;
    nameError = '';
    await tick();
    nameInput?.focus();
    nameInput?.select();
  }

  // 個案拖到「新增群組」上放開：先問名稱，按下 Enter 才建立群組並加入
  $effect(() => {
    if (caseDrag.waitingForGroup) void startAdding();
  });

  function stopNaming() {
    caseDrag.waitingForGroup = null;
    adding = false;
    renamingId = null;
    nameValue = '';
    nameError = '';
  }

  async function commitName() {
    if (saving) return;
    const name = nameValue.trim();
    const current = sidebar.groups.find((group) => group.id === renamingId);
    // 沒有輸入、或名稱沒變，就當作取消
    if (!name || (current && current.name === name)) {
      stopNaming();
      return;
    }
    saving = true;
    try {
      if (renamingId !== null) await renameGroup(renamingId, name);
      else {
        const joining = caseDrag.waitingForGroup;
        const id = await createGroup(name);
        if (joining) await joinGroup(joining, id, name);
      }
      stopNaming();
    } catch (error) {
      nameError = groupErrorText(error);
      nameInput?.focus();
    } finally {
      saving = false;
    }
  }

  /** 把拖過來的個案放進剛建立的群組 */
  async function joinGroup(item: { id: number; name: string }, groupId: number, group: string) {
    const current = sidebar.groups
      .filter((own) => own.members.some((member) => member.id === item.id))
      .map((own) => own.id);
    try {
      const undo = await setCaseGroups(item.id, [...current, groupId]);
      showToast(t('sidebarDrag.done.join', { name: item.name, group }), {
        action: { label: t('common.undo'), run: undo }
      });
    } catch (error) {
      // 群組已經建立，不可留在輸入名稱的畫面
      console.error('把個案加入新群組失敗:', error);
      showProblem(t('sidebar.failed'), t('common.tryAgainLater'), 'sidebarDrag.failed');
    }
  }

  function onNameKeydown(event: KeyboardEvent) {
    // 正在選字（注音、拼音）時按的 Enter 屬於輸入法
    if (isInputMethodKey(event)) return;
    if (event.key === 'Enter') {
      event.preventDefault();
      void commitName();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      stopNaming();
    }
  }

  function onNameBlur() {
    // 有錯誤訊息時留著讓使用者修改；否則離開輸入框就存入
    if (!nameError) void commitName();
  }

  // --- 更多操作與右鍵選單（畫布 A109） ---
  let moreButtons = $state<Record<number, HTMLButtonElement | undefined>>({});

  function groupMenu(group: SidebarGroup): MenuContent {
    const index = visibleGroups.indexOf(group);
    const items: MenuEntry[] = [
      { label: t('sidebar.group.rename'), run: () => startRenaming(group) }
    ];
    if (index > 0) items.push({ label: t('sidebar.group.moveUp'), run: () => move(group, -1) });
    if (index < visibleGroups.length - 1) {
      items.push({ label: t('sidebar.group.moveDown'), run: () => move(group, 1) });
    }
    items.push('separator');
    if (canAddGroup) items.push({ label: t('sidebar.group.new'), run: startAdding });
    items.push({
      label: t('sidebar.group.menu.delete'),
      danger: true,
      run: () => askDelete(group)
    });
    return { heading: group.name, items };
  }

  let deleting = $state<SidebarGroup | null>(null);
  let deleteOpen = $state(false);
  let deleteBusy = $state(false);
  let deleteFailed = $state(false);

  async function move(group: SidebarGroup, step: -1 | 1) {
    const ids = sidebar.groups.map((item) => item.id);
    const visible = visibleGroups.map((item) => item.id);
    const next = moveAmong(ids, visible, group.id, visible.indexOf(group.id) + step);
    await keepFocus(() => saveOrder(next));
  }

  async function saveOrder(ids: number[]) {
    dismissProblem('sidebar.group.orderFailed');
    try {
      await reorderGroups(ids);
    } catch (error) {
      showProblem(
        t('sidebar.group.orderFailed'),
        t('sidebar.group.orderFailed.next'),
        'sidebar.group.orderFailed'
      );
      console.error('調整群組順序失敗:', error);
    }
  }

  function askDelete(group: SidebarGroup) {
    deleting = group;
    deleteFailed = false;
    deleteOpen = true;
  }

  async function confirmDelete() {
    if (!deleting) return;
    deleteBusy = true;
    deleteFailed = false;
    try {
      await deleteGroup(deleting.id);
      deleteOpen = false;
    } catch (error) {
      deleteFailed = true;
      console.error('刪除群組失敗:', error);
    } finally {
      deleteBusy = false;
    }
  }

  // --- 拖曳排序 ---
  // 用指標事件自己做：Tauri 在 Windows 上會攔下瀏覽器內建的拖放。
  let dragId = $state<number | null>(null);
  /** 放開後會插入的位置（不含被拖曳的群組），null 表示還沒移動 */
  let dropIndex = $state<number | null>(null);
  let groupsEl = $state<HTMLElement | null>(null);

  // 看得到的其他群組（關閉的群組不在畫面上，不參與拖曳）
  let others = $derived(visibleGroups.filter((group) => group.id !== dragId));

  function onGripDown(event: PointerEvent, group: SidebarGroup) {
    if (event.button !== 0) return;
    event.preventDefault();
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    dragId = group.id;
    dropIndex = null;
  }

  function onGripMove(event: PointerEvent) {
    if (dragId === null || !groupsEl) return;
    let index = 0;
    for (const group of others) {
      const head = groupsEl.querySelector<HTMLElement>(`[data-group-head="${group.id}"]`);
      if (!head) continue;
      const box = head.getBoundingClientRect();
      if (event.clientY > box.top + box.height / 2) index += 1;
    }
    dropIndex = index;
  }

  function onGripUp() {
    if (dragId === null) return;
    const ids = sidebar.groups.map((group) => group.id);
    const visible = visibleGroups.map((group) => group.id);
    const next = dropIndex === null ? ids : moveAmong(ids, visible, dragId, dropIndex);
    dragId = null;
    dropIndex = null;
    if (next.join() !== ids.join()) void saveOrder(next);
  }

  function onGripCancel() {
    dragId = null;
    dropIndex = null;
  }

  /** 拖曳時在這個群組上方畫插入線 */
  function dropsBefore(group: SidebarGroup): boolean {
    return dragId !== null && dropIndex !== null && others[dropIndex]?.id === group.id;
  }

  /** 拖曳到最後時，插入線畫在這個群組下方 */
  let dropsAfter = $derived(
    dragId !== null && dropIndex !== null && dropIndex >= others.length && others.length > 0
      ? others[others.length - 1].id
      : null
  );

  // --- 拖曳個案 ---
  let draggingCase = $derived(caseDrag.current !== null);

  /** 放開後會加入這個區塊：標示區塊名稱（調整順序時改畫插入線） */
  function isTarget(key: 'pinned' | 'new' | number): boolean {
    const { place, effect } = caseDrag;
    if (!place || !effect || effect.kind === 'reorder' || effect.kind === 'already') return false;
    if (key === 'pinned') return place.kind === 'pinned';
    if (key === 'new') return place.kind === 'newGroup';
    return place.kind === 'group' && place.id === key;
  }

  /** 調整順序時，插入線畫在哪位個案的上方；'end' 是最後一位的下方 */
  function insertAt(source: DragSource, items: SidebarCase[]): number | 'end' | null {
    const { place, effect, current } = caseDrag;
    if (effect?.kind !== 'reorder' || !current || !sameBlock(source, current.source)) return null;
    if (place?.kind !== 'group' && place?.kind !== 'pinned') return null;
    const others = items.filter((item) => item.id !== current.item.id);
    return others[place.index ?? 0]?.id ?? 'end';
  }
</script>

{#snippet chevron(open: boolean)}
  <svg class="i" viewBox="0 0 24 24" aria-hidden="true">
    <path d={open ? 'M6 9l6 6 6-6' : 'M9 6l6 6-6 6'} />
  </svg>
{/snippet}

{#snippet nameField(label: string)}
  <div class="naming" class:tn-field-error={!!nameError}>
    <input
      class="tn-input"
      bind:this={nameInput}
      bind:value={nameValue}
      onkeydown={onNameKeydown}
      onblur={onNameBlur}
      oninput={() => (nameError = '')}
      maxlength={GROUP_NAME_MAX}
      placeholder={t('sidebar.group.name')}
      aria-label={label}
      aria-invalid={nameError ? 'true' : undefined}
      autocomplete="off"
      spellcheck="false"
    />
    {#if nameError}<span class="tn-hint" role="alert">{nameError}</span>{/if}
  </div>
{/snippet}

{#snippet caseName(item: SidebarCase)}
  {#if sidebarSettings.names === 'code'}
    <span class="name code">{item.client_id || '—'}</span>
  {:else}
    <span class="name">{item.name}</span>
    {#if sidebarSettings.names === 'both'}<span class="code">{item.client_id}</span>{/if}
  {/if}
{/snippet}

{#snippet addButton()}
  {#if adding}
    {@render nameField(t('sidebar.group.new'))}
  {:else if canAddGroup}
    <button
      type="button"
      class="tn-nav add"
      class:target={isTarget('new')}
      data-drop="new"
      onclick={() => void startAdding()}
    >
      <svg class="i" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
      {t('sidebar.group.new')}
    </button>
  {/if}
{/snippet}

{#snippet caseLink(item: SidebarCase, source: DragSource)}
  <a
    class="tn-nav"
    class:sub={source.kind !== 'pinned'}
    class:dragged={isDraggedFrom(source, item.id)}
    href={resolve('/cases/[id=integer]', { id: item.id })}
    data-drop-case={item.id}
    oncontextmenu={contextMenu(() =>
      caseMenu(
        item,
        source.kind === 'group' ? source.id : source.kind === 'pinned' ? 'pinned' : undefined
      )
    )}
    {@attach draggableCase(item, source)}
  >
    {#if source.kind === 'pinned'}
      <svg class="i pin" viewBox="0 0 24 24" aria-hidden="true">
        <path d="M9 4h6l-1 6 3 3H7l3-3zM12 13v7" />
      </svg>
    {/if}{@render caseName(item)}
  </a>
{/snippet}

<!-- 可以調整順序的個案；拖曳時在插入的位置畫線 -->
{#snippet caseRows(items: SidebarCase[], source: DragSource)}
  {@const at = insertAt(source, items)}
  {#each items as item (item.id)}
    {#if at === item.id}<div class="insert"></div>{/if}
    {@render caseLink(item, source)}
  {/each}
  {#if at === 'end'}<div class="insert"></div>{/if}
{/snippet}

{#snippet groupBlock(group: SidebarGroup)}
  <div
    class="group"
    class:dragging={dragId === group.id}
    class:drop-before={dropsBefore(group)}
    data-drop={group.id}
  >
    {#if renamingId === group.id}
      {@render nameField(t('sidebar.group.renameLabel', { name: group.name }))}
    {:else}
      <!-- 右鍵選單與「更多操作」的內容相同 -->
      <div
        class="head"
        class:target={isTarget(group.id)}
        role="group"
        aria-label={group.name}
        data-group-head={group.id}
        oncontextmenu={contextMenu(() => groupMenu(group))}
      >
        <button
          type="button"
          class="grp"
          aria-expanded={group.is_collapsed ? 'false' : 'true'}
          onclick={() => void setGroupCollapsed(group.id, !group.is_collapsed)}
        >
          {@render chevron(!group.is_collapsed)}<span class="name">{group.name}</span>
          {#if group.is_collapsed}
            <span class="sp"></span><span class="tn-badge">{group.members.length}</span>
          {/if}
        </button>
        <div class="actions" class:shown={isMenuOpen(moreButtons[group.id]) || dragId === group.id}>
          <button
            type="button"
            class="mini"
            bind:this={moreButtons[group.id]}
            aria-label={t('sidebar.group.more', { name: group.name })}
            aria-haspopup="menu"
            aria-expanded={isMenuOpen(moreButtons[group.id]) ? 'true' : 'false'}
            onclick={(event) => toggleMenu(event.currentTarget, groupMenu(group), { align: 'end' })}
          >
            <svg class="i dots" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M5 12h.01M12 12h.01M19 12h.01" />
            </svg>
          </button>
          {#if visibleGroups.length > 1}
            <button
              type="button"
              class="mini grip"
              tabindex="-1"
              aria-label={t('sidebar.group.drag')}
              title={t('sidebar.group.drag')}
              onpointerdown={(event) => onGripDown(event, group)}
              onpointermove={onGripMove}
              onpointerup={onGripUp}
              onpointercancel={onGripCancel}
            >
              <svg class="i dots" viewBox="0 0 24 24" aria-hidden="true">
                <path d="M9 6h.01M15 6h.01M9 12h.01M15 12h.01M9 18h.01M15 18h.01" />
              </svg>
            </button>
          {/if}
        </div>
      </div>
    {/if}
    {#if !group.is_collapsed}
      {@render caseRows(group.members, { kind: 'group', id: group.id })}
      {#if group.members.length === 0}<p class="hint">{t('sidebar.group.empty')}</p>{/if}
    {/if}
  </div>
  {#if dropsAfter === group.id}<div class="drop-end"></div>{/if}
{/snippet}

<div class="blocks" bind:this={groupsEl}>
  {#if addAfter === null}{@render addButton()}{/if}
  {#each shown as block (block.key)}
    {#if block.kind === 'pinned'}
      <!-- 還沒有釘選時不顯示，拖曳個案時才出現供放開 -->
      {#if sidebar.pinned.length > 0 || draggingCase}
        <div data-drop="pinned">
          <button
            type="button"
            class="grp"
            class:target={isTarget('pinned')}
            aria-expanded={pinnedOpen ? 'true' : 'false'}
            onclick={() => toggleBlock('pinned')}
          >
            {@render chevron(pinnedOpen)}{t('sidebar.pinned')}
            {#if !pinnedOpen}
              <span class="sp"></span><span class="tn-badge">{sidebar.pinned.length}</span>
            {/if}
          </button>
          {#if pinnedOpen}{@render caseRows(sidebar.pinned, { kind: 'pinned' })}{/if}
        </div>
      {/if}
    {:else if block.kind === 'recent'}
      {#if recent.length > 0}
        <button
          type="button"
          class="grp"
          aria-expanded={recentOpen ? 'true' : 'false'}
          onclick={() => toggleBlock('recent')}
        >
          {@render chevron(recentOpen)}{t('sidebar.recent')}
        </button>
        {#if recentOpen}
          {#each recent as item (item.id)}
            {@render caseLink(item, { kind: 'recent' })}
          {/each}
        {/if}
      {/if}
    {:else}
      {@render groupBlock(block.group)}
    {/if}
    {#if addAfter === block.key}{@render addButton()}{/if}
  {/each}
</div>

<Dialog
  bind:open={deleteOpen}
  title={t('sidebar.group.delete.title', { name: deleting?.name ?? '' })}
  role="alertdialog"
  dismissible={!deleteBusy}
>
  <p class="body">{t('sidebar.group.delete.body')}</p>
  {#if deleteFailed}
    <Alert tone="danger" title={t('sidebar.failed')}>{t('common.tryAgainLater')}</Alert>
  {/if}
  {#snippet actions()}
    <Button onclick={() => (deleteOpen = false)} disabled={deleteBusy}>
      {t('common.cancel')}
    </Button>
    <Button variant="danger" disabled={deleteBusy} onclick={() => void confirmDelete()}>
      {t('sidebar.group.delete')}
    </Button>
  {/snippet}
</Dialog>

<style>
  a.tn-nav {
    text-decoration: none;
  }
  .i {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.75;
    stroke-linecap: round;
    stroke-linejoin: round;
    flex: none;
  }
  .sp {
    flex: 1;
    min-width: 0;
  }
  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* 區塊標題（畫布的 .grp） */
  .grp {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    min-width: 0;
    margin-top: 8px;
    padding: 5px 8px;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    font: var(--text-overline);
    letter-spacing: 0.04em;
    color: var(--ink-muted);
    cursor: pointer;
    text-align: left;
  }
  .grp:hover {
    background: var(--surface-hover);
  }
  .grp .i {
    width: 14px;
    height: 14px;
  }
  .grp .tn-badge {
    font-size: 12px;
    font-weight: 400;
  }
  .sub {
    padding-left: 36px;
  }
  .add {
    color: var(--ink-muted);
  }
  .hint {
    margin: 0;
    padding: 4px 12px 4px 36px;
    font-size: 13px;
    color: var(--ink-muted);
  }

  .blocks {
    display: flex;
    flex-direction: column;
  }
  .code {
    flex: none;
    margin-left: auto;
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--ink-muted);
  }
  .name.code {
    flex: 0 1 auto;
    margin-left: 0;
    font-size: 13px;
    color: inherit;
  }
  .group {
    position: relative;
  }
  .group.dragging {
    opacity: 0.45;
  }
  .group.drop-before::before,
  .drop-end {
    content: '';
    display: block;
    height: 2px;
    margin: 3px 8px 0;
    border-radius: 1px;
    background: var(--brand-strong);
  }
  .head {
    position: relative;
    display: flex;
    align-items: center;
    margin-top: 8px;
    border-radius: var(--radius-md);
  }
  .head:hover,
  .head:focus-within {
    background: var(--surface-hover);
  }
  .head .grp {
    flex: 1;
    margin-top: 0;
  }
  .head .grp:hover {
    background: transparent;
  }
  /* 握把與更多操作：滑鼠移上去或用鍵盤走到時才出現 */
  .actions {
    display: none;
    align-items: center;
    flex: none;
    padding-right: 4px;
  }
  .head:hover .actions,
  .head:focus-within .actions,
  .actions.shown {
    display: flex;
  }
  .mini {
    width: 22px;
    height: 22px;
    display: grid;
    place-content: center;
    padding: 0;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--ink-muted);
    cursor: pointer;
  }
  .mini:hover {
    background: var(--line);
    color: var(--ink);
  }
  .mini .i {
    width: 14px;
    height: 14px;
  }
  .dots {
    stroke-width: 2.5;
  }
  .grip {
    cursor: grab;
    touch-action: none;
  }
  .dragging .grip {
    cursor: grabbing;
  }
  /* 拖曳個案：被拖曳的那一列、放開後會加入的區塊、調整順序的插入線 */
  .dragged {
    opacity: 0.45;
  }
  .target,
  .target:hover {
    background: var(--brand-soft);
    color: var(--brand-strong);
    box-shadow: 0 0 0 2px var(--brand);
  }
  .target .grp {
    color: inherit;
  }
  .insert {
    height: 2px;
    margin: 0 8px;
    border-radius: 1px;
    background: var(--brand-strong);
  }

  .naming {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 8px;
    padding: 0 2px;
  }
  .naming .tn-input {
    width: 100%;
    height: 32px;
    font-size: 14px;
    box-sizing: border-box;
  }
  .naming .tn-hint {
    font-size: 12px;
    padding: 0 4px;
  }
  .body {
    margin: 0;
    color: var(--ink);
  }
</style>
