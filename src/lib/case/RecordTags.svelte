<!--
  紀錄標籤（畫布 A6 下方那一列）：已加的標籤、移除、新增標籤。
  value 是「#睡眠 #家庭」的字串，與個案標籤的寫法相同。輸入時空白與標點都是分隔，一次可以加多個。
-->
<script lang="ts">
  import './case.css';
  import { invoke } from '@tauri-apps/api/core';
  import { onMount, tick } from 'svelte';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { addTags, formatHashTags, parseHashTags, rankTags } from '#lib/utils/tagUtils.ts';
  import type { Case } from '#lib/types.ts';
  import { isInputMethodKey } from '#lib/ui/composing.ts';

  type Props = {
    value?: string;
    /**
     * 嵌在個案頁直接修改個案標籤：一開始就可以輸入，不顯示名稱。
     * 何時儲存與取消由外層決定，沒有要再加時（空白時按 Enter）呼叫。
     */
    ondone?: () => void;
  };
  let { value = $bindable(''), ondone }: Props = $props();

  const SUGGESTIONS = 8;

  let tags = $derived(parseHashTags(value));
  let adding = $state(false);
  let text = $state('');
  let input = $state<HTMLInputElement>();
  let opener = $state<HTMLButtonElement>();
  /** 其他紀錄與個案用過的標籤，常用的在前；第一次按「新增標籤」時才讀 */
  let used = $state.raw<string[] | null>(null);
  let suggestions = $derived.by(() => {
    const typed = text.trim().replace(/^#+/, '').toLowerCase();
    const own = new Set(tags.map((tag) => tag.toLowerCase()));
    return (used ?? [])
      .filter((tag) => !own.has(tag.toLowerCase()) && tag.toLowerCase().includes(typed))
      .slice(0, SUGGESTIONS);
  });

  async function start() {
    adding = true;
    await tick();
    input?.focus();
    if (used) return;
    try {
      const [records, cases] = await Promise.all([
        invoke<string[]>('list_record_tags'),
        invoke<Case[]>('list_cases')
      ]);
      used = rankTags([...records, ...cases.map((item) => item.case_tags ?? '')]);
    } catch (error) {
      // 沒有建議仍可自行輸入
      console.error('讀取用過的標籤失敗:', error);
    }
  }

  /** 把打到一半的文字加成標籤。儲存前由外層呼叫：按 Ctrl S 時焦點還在輸入框裡 */
  export function commit() {
    if (adding && text.trim()) add(text);
  }

  function add(added: string) {
    value = addTags(value, added);
    text = '';
  }

  async function finish(refocus: boolean) {
    adding = false;
    text = '';
    if (!refocus) return;
    await tick();
    opener?.focus();
  }

  function onKeydown(event: KeyboardEvent) {
    // 正在選字（注音、拼音）時按的 Enter 屬於輸入法
    if (isInputMethodKey(event)) return;
    if (event.key === 'Enter') {
      event.preventDefault();
      if (text.trim()) add(text);
      else if (ondone) ondone();
      else void finish(true);
    }
  }

  // 焦點在輸入框、建議或移除按鈕時都可以按 Esc 收起
  function onEscape(event: KeyboardEvent) {
    if (ondone || event.key !== 'Escape' || !adding || isInputMethodKey(event)) return;
    event.preventDefault();
    void finish(true);
  }

  function onFocusOut(event: FocusEvent) {
    if (ondone) return;
    const group = event.currentTarget as HTMLElement;
    const next = event.relatedTarget as Node | null;
    if (next && group.contains(next)) return;
    // Windows（Chromium）移除有焦點的按鈕時也會送出這個事件，例如「新增標籤」換成輸入框的那一刻。
    // 等畫面更新、焦點移到定位之後再看是否真的離開
    setTimeout(() => {
      // 切換到其他程式時視窗也會失去焦點，回來後繼續輸入
      if (!adding || !document.hasFocus() || group.contains(document.activeElement)) return;
      // 打了字就去按別的地方（例如儲存紀錄），視為要加入
      commit();
      void finish(false);
    });
  }

  onMount(() => {
    if (ondone) void start();
  });

  async function remove(tag: string) {
    value = formatHashTags(tags.filter((own) => own !== tag));
    await tick();
    (adding ? input : opener)?.focus();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="cp-row all"
  role="group"
  aria-label={t('record.tags')}
  onfocusout={onFocusOut}
  onkeydown={onEscape}
>
  {#if !ondone}<span class="cp-lbl">{t('record.tags')}</span>{/if}
  {#each tags as tag (tag)}
    <span class="tn-tag own">
      #{tag}
      <button
        type="button"
        class="remove"
        aria-label={t('record.tags.remove', { tag })}
        title={t('record.tags.remove', { tag })}
        onclick={() => void remove(tag)}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 7l10 10M17 7 7 17" /></svg>
      </button>
    </span>
  {/each}
  {#if adding}
    <span class="adding">
      <input
        class="tn-input new"
        bind:this={input}
        bind:value={text}
        onkeydown={onKeydown}
        aria-label={t('record.tags.input')}
        placeholder={t(ondone ? 'record.tags.add' : 'record.tags.placeholder')}
        maxlength="60"
        autocomplete="off"
        spellcheck="false"
      />
      {#if suggestions.length > 0}
        <!-- 浮在輸入框上方：收起時下面的按鈕不會移動，否則第一下會點不到 -->
        <span class="cp-row suggestions">
          {#each suggestions as tag (tag)}
            <!-- 按下時不搶走輸入框的焦點，否則這一列會在點到之前就收起 -->
            <button
              type="button"
              class="suggestion"
              onmousedown={(event) => event.preventDefault()}
              onclick={() => {
                add(tag);
                input?.focus();
              }}
            >
              #{tag}
            </button>
          {/each}
        </span>
      {/if}
    </span>
  {:else}
    <button type="button" class="chip" bind:this={opener} onclick={() => void start()}>
      {t('record.tags.add')}
    </button>
  {/if}
</div>

<style>
  .all {
    flex: 1;
    min-width: 0;
    flex-wrap: wrap;
    gap: 8px;
  }
  .adding {
    position: relative;
  }
  .suggestions {
    position: absolute;
    left: 0;
    bottom: calc(100% + 6px);
    z-index: 1;
    width: max-content;
    max-width: 360px;
    flex-wrap: wrap;
    gap: 6px;
    padding: 10px;
    border-radius: var(--radius-md);
    background: var(--surface);
    border: 1px solid var(--line);
    box-shadow: var(--shadow-md);
  }
  .own {
    padding-right: 4px;
  }
  .remove {
    display: grid;
    place-content: center;
    width: 20px;
    height: 20px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: transparent;
    color: inherit;
    cursor: pointer;
  }
  .remove svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
  }
  .remove:hover {
    background: var(--surface-hover);
    color: var(--ink);
  }
  .chip,
  .suggestion {
    font: inherit;
    font-size: 13px;
    border-radius: var(--radius-pill);
    color: var(--ink);
    cursor: pointer;
    white-space: nowrap;
  }
  .chip {
    font-weight: 500;
    line-height: 26px;
    padding: 0 12px;
    border: 1px solid var(--line-strong);
    background: var(--surface);
  }
  .suggestion {
    line-height: 24px;
    padding: 0 10px;
    border: 1px dashed var(--line-strong);
    background: transparent;
  }
  .chip:hover,
  .suggestion:hover {
    background: var(--surface-hover);
  }
  .chip:focus-visible,
  .suggestion:focus-visible,
  .remove:focus-visible {
    outline: 2px solid var(--brand);
    outline-offset: 1px;
  }
  .new {
    width: 140px;
    height: 32px;
    font-size: 14px;
  }
</style>
