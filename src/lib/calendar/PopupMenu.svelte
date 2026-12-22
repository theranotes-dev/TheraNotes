<!--
  點選晤談後的選單（畫布 A37）。出現在被點的那一格旁邊，超出視窗時往內移。
  鍵盤：開啟時焦點在第一項，上下鍵移動，Esc 或 Tab 關閉並回到原本的按鈕。
-->
<script lang="ts" module>
  export type MenuItem = { label: string; run: () => void } | 'separator';
</script>

<script lang="ts">
  import { tick } from 'svelte';

  type Props = {
    open?: boolean;
    /** 選單要貼著的元素（被點的那一格） */
    anchor: HTMLElement | null;
    /** 選單最上面的說明，例如個案姓名與時段 */
    heading: string;
    items: MenuItem[];
  };

  let { open = $bindable(false), anchor, heading, items }: Props = $props();

  let menu = $state<HTMLDivElement>();
  let position = $state({ top: 0, left: 0 });

  const WIDTH = 208;
  const GAP = 6;

  function place() {
    if (!anchor || !menu) return;
    const box = anchor.getBoundingClientRect();
    const height = menu.offsetHeight;
    let top = box.bottom + GAP;
    if (top + height > window.innerHeight - 8) top = Math.max(8, box.top - height - GAP);
    // 與觸發的位置左側對齊，右邊放不下時改成右側對齊
    let left = box.left;
    if (left + WIDTH > window.innerWidth - 8) left = box.right - WIDTH;
    left = Math.max(8, Math.min(left, window.innerWidth - WIDTH - 8));
    position = { top, left };
  }

  function buttons(): HTMLButtonElement[] {
    return [...(menu?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]') ?? [])];
  }

  $effect(() => {
    if (!open) return;
    void tick().then(() => {
      place();
      buttons()[0]?.focus();
    });
    const close = (event: Event) => {
      const target = event.target as Node | null;
      if (target && (menu?.contains(target) || anchor?.contains(target))) return;
      open = false;
    };
    const onScroll = () => (open = false);
    document.addEventListener('pointerdown', close, true);
    window.addEventListener('resize', onScroll);
    document.addEventListener('scroll', onScroll, true);
    return () => {
      document.removeEventListener('pointerdown', close, true);
      window.removeEventListener('resize', onScroll);
      document.removeEventListener('scroll', onScroll, true);
    };
  });

  function closeAndReturn() {
    open = false;
    anchor?.focus();
  }

  function onkeydown(event: KeyboardEvent) {
    const list = buttons();
    const index = list.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      const step = event.key === 'ArrowDown' ? 1 : -1;
      list[(index + step + list.length) % list.length]?.focus();
    } else if (event.key === 'Home') {
      event.preventDefault();
      list[0]?.focus();
    } else if (event.key === 'End') {
      event.preventDefault();
      list[list.length - 1]?.focus();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      closeAndReturn();
    } else if (event.key === 'Tab') {
      event.preventDefault();
      closeAndReturn();
    }
  }

  function choose(item: Exclude<MenuItem, 'separator'>) {
    open = false;
    item.run();
  }
</script>

{#if open}
  <div
    bind:this={menu}
    class="menu"
    role="menu"
    tabindex="-1"
    aria-label={heading}
    style:top="{position.top}px"
    style:left="{position.left}px"
    style:width="{WIDTH}px"
    {onkeydown}
  >
    <div class="heading" aria-hidden="true">{heading}</div>
    {#each items as item, index (index)}
      {#if item === 'separator'}
        <div class="line" role="separator"></div>
      {:else}
        <button type="button" role="menuitem" tabindex="-1" onclick={() => choose(item)}>
          {item.label}
        </button>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .menu {
    position: fixed;
    z-index: 30;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 6px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-lg, var(--shadow-md));
  }
  .heading {
    padding: 6px 10px 4px;
    font-size: 13px;
    line-height: 1.45;
    color: var(--ink-muted);
  }
  .line {
    height: 1px;
    background: var(--line);
    margin: 4px 0;
  }
  button {
    display: block;
    width: 100%;
    padding: 8px 10px;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    font: inherit;
    font-size: 14px;
    color: var(--ink);
    text-align: left;
    cursor: pointer;
  }
  button:hover,
  button:focus-visible {
    background: var(--surface-hover);
    outline: none;
  }
</style>
