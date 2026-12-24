<!--
  時間欄位（設計系統 tn-field）。value 是 14:00 這種寫法，沒填是空字串。不要直接用 <input type="time">。
  Windows 用瀏覽器內建的時間欄位；Mac 與 Linux 用自己做的兩格（原因見 timeInput.ts 的 systemTimeFieldWorks）：
  數字直接打，打滿換下一格；左右鍵或 : 換格，上下鍵加減，Backspace 清除，Enter 送出表單。
-->
<script lang="ts">
  import { untrack } from 'svelte';
  import { t } from '#lib/i18n/index.svelte.ts';
  import {
    digitOf,
    eraseTime,
    partText,
    readTime,
    stepTime,
    systemTimeFieldWorks,
    typeDigit,
    writeTime,
    type TimePart,
    type TimeState
  } from './timeInput.ts';

  type Props = {
    label: string;
    value?: string | null;
    /** 顯示在欄位下方的錯誤 */
    error?: string;
    /** 錯誤說明寫在別處時（例如開始與結束共用一句），只標示欄位；說明的 id 給 describedby */
    invalid?: boolean;
    describedby?: string;
    id?: string;
    class?: string;
    /** 使用者改了時間 */
    onedit?: (value: string) => void;
  };
  let {
    label,
    value = $bindable(''),
    error,
    invalid = false,
    describedby,
    id,
    class: extraClass = '',
    onedit
  }: Props = $props();

  const uid = $props.id();
  let inputId = $derived(id ?? `time-${uid}`);
  let messageId = $derived(`${inputId}-message`);
  let wrong = $derived(invalid || !!error);
  let description = $derived(error ? messageId : describedby);

  const builtIn = systemTimeFieldWorks();
  const PARTS: TimePart[] = ['hour', 'minute'];

  let time = $state.raw<TimeState>(
    untrack(() => ({ ...readTime(value), part: 'hour', first: null }))
  );
  let box = $state<HTMLElement>();
  const cells = $state<Record<TimePart, HTMLElement | undefined>>({
    hour: undefined,
    minute: undefined
  });

  // 外部改了 value（例如帶入草稿、清空固定時段）時重新顯示
  $effect(() => {
    const outside = readTime(value);
    untrack(() => {
      if (outside.hour !== time.hour || outside.minute !== time.minute) {
        time = { ...outside, part: time.part, first: null };
      }
    });
  });

  function change(next: TimeState) {
    // 先移動焦點：接著打的數字才會由下一格接手
    if (next.part !== time.part) cells[next.part]?.focus();
    time = next;
    const written = writeTime(next);
    if (written === value) return;
    value = written;
    onedit?.(written);
  }

  function goTo(part: TimePart) {
    cells[time.hour === null ? 'hour' : part]?.focus();
  }

  function onCellFocus(part: TimePart) {
    time = { ...time, part, first: null };
  }

  /** 與內建的欄位相同，按 Enter 等於按下表單的送出按鈕；不在表單裡時由外層處理 */
  function submit(event: KeyboardEvent) {
    const form = box?.closest('form');
    if (!form) return;
    event.preventDefault();
    const button = [...form.elements].find(
      (own) => own instanceof HTMLButtonElement && own.type === 'submit'
    );
    if (button instanceof HTMLButtonElement) button.click();
    else form.requestSubmit();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const digit = digitOf(event);
    if (digit !== null) change(typeDigit(time, digit));
    else if (event.key === 'ArrowUp') change(stepTime(time, 1));
    else if (event.key === 'ArrowDown') change(stepTime(time, -1));
    else if (event.key === 'Backspace' || event.key === 'Delete') change(eraseTime(time));
    else if (event.key === 'ArrowLeft') goTo('hour');
    // 打 15:30 時，打完 15 已經換到「分」，冒號不必再做什麼
    else if (event.key === 'ArrowRight' || [':', '：', '.', ' '].includes(event.key))
      goTo('minute');
    else {
      if (event.key === 'Enter') submit(event);
      return;
    }
    event.preventDefault();
  }

  /** 按在框內的任何地方都能開始修改 */
  function onpointerdown(event: PointerEvent) {
    if (event.button !== 0) return;
    event.preventDefault();
    const minute = cells.minute?.getBoundingClientRect();
    goTo(minute && event.clientX >= minute.left - 2 ? 'minute' : 'hour');
  }
</script>

<!-- 標籤不包住說明文字，否則說明會被念成欄位名稱的一部分 -->
<div class={['tn-field', wrong && 'tn-field-error', extraClass]}>
  {#if builtIn}
    <label class="label" for={inputId}>{label}</label>
    <input
      class="tn-input"
      id={inputId}
      type="time"
      bind:value
      oninput={(event) => onedit?.(event.currentTarget.value)}
      aria-invalid={wrong ? 'true' : undefined}
      aria-describedby={description}
    />
  {:else}
    <!-- 兩格不是表單元素，label 不會把焦點移過來，要自己移。鍵盤用 Tab 就能到，不需要另外處理 -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <span class="label" id="{inputId}-label" onclick={() => goTo('hour')}>{label}</span>
    <div
      class="tn-input cells"
      role="group"
      aria-labelledby="{inputId}-label"
      aria-describedby={description}
      bind:this={box}
      {onpointerdown}
    >
      {#each PARTS as part (part)}
        {#if part === 'minute'}<span aria-hidden="true">:</span>{/if}
        <span
          class="cell"
          id={part === 'hour' ? inputId : undefined}
          role="spinbutton"
          tabindex={part === 'minute' && time.hour === null ? -1 : 0}
          aria-label={t(part === 'hour' ? 'timeField.hour' : 'timeField.minute')}
          aria-valuemin="0"
          aria-valuemax={part === 'hour' ? 23 : 59}
          aria-valuenow={time.hour === null ? undefined : part === 'hour' ? time.hour : time.minute}
          aria-valuetext={time.hour === null ? t('timeField.empty') : partText(time, part)}
          aria-invalid={wrong ? 'true' : undefined}
          bind:this={cells[part]}
          onfocus={() => onCellFocus(part)}
          {onkeydown}
        >
          {partText(time, part)}
        </span>
      {/each}
    </div>
  {/if}
  {#if error}<span class="tn-hint" id={messageId} role="alert">{error}</span>{/if}
</div>

<style>
  /* 與 TextField 相同：設計系統 .tn-field > span 的字級 */
  .label {
    font-size: 14px;
    font-weight: 500;
  }
  .tn-field > .tn-hint {
    font-size: 13px;
    font-weight: 400;
  }
  .cells {
    box-sizing: border-box;
    display: flex;
    align-items: center;
    cursor: text;
    font-variant-numeric: tabular-nums;
    user-select: none;
    -webkit-user-select: none;
  }
  /* 與設計系統 .tn-input:focus 相同 */
  .cells:focus-within {
    outline: 2px solid var(--focus-ring);
    outline-offset: 1px;
    border-color: var(--brand-strong);
  }
  .cell {
    padding: 1px 2px;
    border-radius: 4px;
    outline: none;
  }
  .cell:focus {
    background: var(--brand-strong);
    color: var(--on-brand);
  }
</style>
