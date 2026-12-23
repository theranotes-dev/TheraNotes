<!--
  文字欄位（設計系統 tn-field）：標籤、輸入框、說明或錯誤訊息。
  有 error 時改顯示錯誤訊息，輸入框標成無效，螢幕閱讀器會念出訊息。
-->
<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';

  type Props = Omit<HTMLInputAttributes, 'value'> & {
    label: string;
    value?: string;
    hint?: string;
    error?: string;
  };

  let {
    label,
    value = $bindable(''),
    hint,
    error,
    id,
    class: extraClass = '',
    ...rest
  }: Props = $props();

  const uid = $props.id();
  let inputId = $derived(id ?? `field-${uid}`);
  let message = $derived(error || hint);
  let messageId = $derived(`${inputId}-message`);
</script>

<!-- 標籤不包住說明文字，否則說明會被念成欄位名稱的一部分 -->
<div class={['tn-field', error && 'tn-field-error', extraClass]}>
  <label class="label" for={inputId}>{label}</label>
  <input
    class="tn-input"
    id={inputId}
    bind:value
    aria-invalid={error ? 'true' : undefined}
    aria-describedby={message ? messageId : undefined}
    {...rest}
  />
  {#if message}
    <span class="tn-hint" id={messageId} role={error ? 'alert' : undefined}>{message}</span>
  {/if}
</div>

<style>
  /* 與設計系統 .tn-field > span（欄位標籤）相同 */
  .label {
    font-size: 14px;
    font-weight: 500;
    overflow-wrap: anywhere;
  }
  /* 設計系統的 .tn-field > span 會蓋過 .tn-hint 的字級，這裡還原成說明文字的樣式 */
  .tn-field > .tn-hint {
    font-size: 13px;
    font-weight: 400;
  }
</style>
