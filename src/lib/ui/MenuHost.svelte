<!--
  畫出目前打開的選單（menu.svelte.ts），整個程式只需要一份。
  鍵盤：開啟時焦點在第一項；上下鍵、Home、End 移動；向右鍵打開下一層，向左鍵回上一層；
  Esc 或 Tab 關閉，焦點回到原處。超出視窗時往內移。
-->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { isMac } from '#lib/shortcuts.ts';
  import {
    closeMenu,
    currentMenu,
    usesSystemMenu,
    type MenuAction,
    type MenuEntry
  } from './menu.svelte.ts';

  const WIDTH = 228;
  const SUB_WIDTH = 172;
  /** 與按鈕的距離、與視窗邊緣的距離 */
  const GAP = 6;
  const EDGE = 8;
  /** 滑鼠停在有下一層的項目上多久後打開；經過其他項目時也等這麼久才收起 */
  const HOVER_MS = 160;

  let menu = $derived(currentMenu());
  let root = $state<HTMLElement>();
  let main = $state<HTMLElement>();
  let sub = $state<HTMLElement>();
  let position = $state({ top: 0, left: 0 });
  let subPosition = $state({ top: 0, left: 0 });
  /** 打開了哪一項的下一層 */
  let subIndex = $state<number | null>(null);
  let hoverTimer: ReturnType<typeof setTimeout> | undefined;

  let subItems = $derived.by<MenuEntry[]>(() => {
    const entry = subIndex === null ? null : menu?.items[subIndex];
    return entry && entry !== 'separator' ? (entry.items ?? []) : [];
  });

  const clamp = (value: number, size: number, limit: number) =>
    Math.max(EDGE, Math.min(value, limit - size - EDGE));

  function place() {
    if (!menu || !main) return;
    const width = main.offsetWidth;
    const height = main.offsetHeight;
    let left = menu.x;
    let top = menu.y;
    if (menu.anchor) {
      const box = menu.anchor.getBoundingClientRect();
      left = menu.align === 'end' ? box.right - width : box.left;
      // 右邊放不下時改成與元素的右側對齊
      if (left + width > window.innerWidth - EDGE) left = box.right - width;
      top = box.bottom + GAP;
      if (top + height > window.innerHeight - EDGE) top = box.top - height - GAP;
    } else {
      if (left + width > window.innerWidth - EDGE) left -= width;
      if (top + height > window.innerHeight - EDGE) top -= height;
    }
    position = {
      left: clamp(left, width, window.innerWidth),
      top: clamp(top, height, window.innerHeight)
    };
  }

  $effect(() => {
    if (!menu) return;
    untrack(() => {
      subIndex = null;
      clearTimeout(hoverTimer);
      void tick().then(() => {
        place();
        itemsOf(main)[0]?.focus({ preventScroll: true });
      });
    });
    const away = (event: Event) => {
      const target = event.target as Node | null;
      if (target && (root?.contains(target) || menu.anchor?.contains(target))) return;
      closeMenu();
    };
    const close = () => closeMenu();
    // 選單太長時本身可以捲動，那不算捲動畫面
    const onScroll = (event: Event) => {
      if (!(event.target instanceof Node && root?.contains(event.target))) closeMenu();
    };
    document.addEventListener('pointerdown', away, true);
    document.addEventListener('scroll', onScroll, true);
    window.addEventListener('resize', close);
    window.addEventListener('blur', close);
    window.addEventListener('hashchange', close);
    return () => {
      clearTimeout(hoverTimer);
      document.removeEventListener('pointerdown', away, true);
      document.removeEventListener('scroll', onScroll, true);
      window.removeEventListener('resize', close);
      window.removeEventListener('blur', close);
      window.removeEventListener('hashchange', close);
    };
  });

  /** 這一層可以選的項目 */
  function roleOf(item: MenuAction) {
    if (item.checked === undefined) return 'menuitem';
    return item.single ? 'menuitemradio' : 'menuitemcheckbox';
  }

  function itemsOf(level: HTMLElement | undefined): HTMLElement[] {
    return level
      ? [...level.querySelectorAll<HTMLElement>('[role^="menuitem"]:not(:disabled)')]
      : [];
  }

  async function openSub(index: number, focusFirst: boolean) {
    clearTimeout(hoverTimer);
    subIndex = index;
    await tick();
    const parent = main?.querySelector<HTMLElement>(`[data-index="${index}"]`);
    if (!parent || !sub || !main) return;
    const row = parent.getBoundingClientRect();
    const box = main.getBoundingClientRect();
    let left = box.right + 4;
    if (left + sub.offsetWidth > window.innerWidth - EDGE) left = box.left - sub.offsetWidth - 4;
    subPosition = {
      left: clamp(left, sub.offsetWidth, window.innerWidth),
      top: clamp(row.top - EDGE + 1, sub.offsetHeight, window.innerHeight)
    };
    if (focusFirst) itemsOf(sub)[0]?.focus({ preventScroll: true });
  }

  function onHover(level: 'main' | 'sub', index: number, item: MenuAction, element: HTMLElement) {
    if (!item.disabled) element.focus({ preventScroll: true });
    clearTimeout(hoverTimer);
    if (level === 'sub' || subIndex === index) return;
    if (item.items && !item.disabled) {
      hoverTimer = setTimeout(() => void openSub(index, false), HOVER_MS);
    } else if (subIndex !== null) {
      hoverTimer = setTimeout(() => (subIndex = null), HOVER_MS);
    }
  }

  function goBack() {
    const target = menu?.returnTo;
    if (target?.isConnected) target.focus({ preventScroll: true });
  }

  function choose(level: 'main' | 'sub', index: number, item: MenuAction, event: MouseEvent) {
    if (item.items) {
      if (level === 'main') void openSub(index, event.detail === 0);
      return;
    }
    // 先把焦點交回去，接著開啟的視窗關閉時才回得到原處
    goBack();
    closeMenu();
    void item.run?.();
  }

  function onKeydown(event: KeyboardEvent) {
    const inSub = !!sub && sub.contains(document.activeElement);
    const list = itemsOf(inSub ? sub : main);
    const index = list.indexOf(document.activeElement as HTMLElement);
    let next: number;
    switch (event.key) {
      case 'ArrowDown':
        next = (index + 1) % list.length;
        break;
      case 'ArrowUp':
        next = (Math.max(index, 0) - 1 + list.length) % list.length;
        break;
      case 'Home':
        next = 0;
        break;
      case 'End':
        next = list.length - 1;
        break;
      case 'ArrowRight': {
        event.preventDefault();
        const at = Number(list[index]?.dataset.index);
        const entry = inSub ? undefined : menu?.items[at];
        if (entry && entry !== 'separator' && entry.items) void openSub(at, true);
        return;
      }
      case 'ArrowLeft': {
        event.preventDefault();
        if (!inSub) return;
        const parent = main?.querySelector<HTMLElement>(`[data-index="${subIndex}"]`);
        subIndex = null;
        parent?.focus({ preventScroll: true });
        return;
      }
      case 'Escape':
      case 'Tab':
        event.preventDefault();
        event.stopPropagation();
        goBack();
        closeMenu();
        return;
      default:
        // 選單開著時，單鍵的快捷鍵（例如行事曆的 T）不作用
        event.stopPropagation();
        return;
    }
    event.preventDefault();
    event.stopPropagation();
    if (!inSub && subIndex !== null) subIndex = null;
    list[next]?.focus();
  }

  // Mac 的 WebKit 按右鍵時，會先把滑鼠下的字詞選取起來，選單後面就多出一塊反白。
  // 按下前沒有這個選取的話就取消；原本就選好的文字（準備複製）不動
  const selected = () => String(window.getSelection() ?? '');
  let selectedBefore = '';
  function beforeContextMenu(event: MouseEvent) {
    const byMouse = event.button === 2 || event.ctrlKey;
    if (!isMac() || !byMouse || usesSystemMenu(event.target)) return;
    if (selected() !== selectedBefore) window.getSelection()?.removeAllRanges();
  }

  /** 沒有自己的選單的地方，按右鍵不出現瀏覽器的「重新整理」等選項 */
  function onContextMenu(event: MouseEvent) {
    if (usesSystemMenu(event.target)) return;
    event.preventDefault();
    if (menu && root?.contains(event.target as Node)) return;
    closeMenu();
  }

  /** macOS 沒有用鍵盤開啟右鍵選單的按鍵，讓 Shift F10 在兩個系統都有效 */
  function onShiftF10(event: KeyboardEvent) {
    if (!isMac() || event.key !== 'F10' || !event.shiftKey) return;
    const target = document.activeElement;
    if (!(target instanceof HTMLElement) || usesSystemMenu(target)) return;
    event.preventDefault();
    const box = target.getBoundingClientRect();
    target.dispatchEvent(
      new MouseEvent('contextmenu', {
        bubbles: true,
        cancelable: true,
        clientX: box.left + 12,
        clientY: box.bottom
      })
    );
  }
</script>

<svelte:window
  onpointerdowncapture={() => (selectedBefore = selected())}
  oncontextmenucapture={beforeContextMenu}
  oncontextmenu={onContextMenu}
  onkeydown={onShiftF10}
/>

{#snippet entries(items: MenuEntry[], level: 'main' | 'sub')}
  {@const marks = items.some((item) => item !== 'separator' && item.checked !== undefined)}
  {#each items as item, index (index)}
    {#if item === 'separator'}
      <div class="line" role="separator"></div>
    {:else}
      <button
        type="button"
        class="item"
        class:danger={item.danger}
        class:open={level === 'main' && subIndex === index}
        role={roleOf(item)}
        tabindex="-1"
        data-index={index}
        disabled={item.disabled}
        aria-checked={item.checked === undefined ? undefined : item.checked ? 'true' : 'false'}
        aria-haspopup={item.items ? 'menu' : undefined}
        aria-expanded={item.items ? (subIndex === index ? 'true' : 'false') : undefined}
        onpointerenter={(event) => onHover(level, index, item, event.currentTarget)}
        onclick={(event) => choose(level, index, item, event)}
      >
        {#if marks}<span class="mark" aria-hidden="true">{item.checked ? '✓' : ''}</span>{/if}
        <span class="label">{item.label}</span>
        {#if item.items}
          <span class="key" aria-hidden="true">›</span>
        {:else if item.shortcut}
          <span class="key">{item.shortcut}</span>
        {/if}
      </button>
    {/if}
  {/each}
{/snippet}

{#if menu}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div bind:this={root} onkeydown={onKeydown}>
    <div
      bind:this={main}
      class="menu"
      role="menu"
      tabindex="-1"
      aria-label={menu.heading}
      style:top="{position.top}px"
      style:left="{position.left}px"
      style:width="{menu.width ?? WIDTH}px"
    >
      <div class="heading" aria-hidden="true">{menu.heading}</div>
      {@render entries(menu.items, 'main')}
    </div>
    {#if subItems.length > 0}
      <div
        bind:this={sub}
        class="menu"
        role="menu"
        tabindex="-1"
        aria-label={menu.heading}
        style:top="{subPosition.top}px"
        style:left="{subPosition.left}px"
        style:width="{SUB_WIDTH}px"
      >
        {@render entries(subItems, 'sub')}
      </div>
    {/if}
  </div>
{/if}

<style>
  .menu {
    position: fixed;
    z-index: 60;
    display: flex;
    flex-direction: column;
    gap: 1px;
    max-height: calc(100vh - 16px);
    padding: 6px;
    box-sizing: border-box;
    overflow-y: auto;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-lg, var(--shadow-md));
    outline: none;
  }
  .heading {
    padding: 5px 10px 4px;
    font-size: 13px;
    line-height: 1.45;
    color: var(--ink-muted);
    overflow-wrap: anywhere;
  }
  .line {
    height: 1px;
    flex: none;
    margin: 4px 0;
    background: var(--line);
  }
  .item {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: none;
    width: 100%;
    padding: 7px 10px;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    font: inherit;
    font-size: 14px;
    line-height: 1.4;
    color: var(--ink);
    text-align: left;
    cursor: pointer;
  }
  .item:hover,
  .item:focus,
  .item.open {
    background: var(--surface-hover);
    outline: none;
  }
  .item:focus-visible {
    box-shadow: inset 0 0 0 1px var(--line-strong);
  }
  .item.danger {
    color: var(--danger);
  }
  .item:disabled {
    background: transparent;
    color: var(--ink-muted);
    opacity: 0.6;
    cursor: default;
  }
  .label {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .mark {
    width: 16px;
    flex: none;
  }
  .key {
    flex: none;
    margin-left: auto;
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--ink-muted);
    white-space: nowrap;
  }
</style>
