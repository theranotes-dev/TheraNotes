<!-- 檔案或資料夾的路徑欄位（畫布 A28、A29、A42）：可以直接輸入，也可以按「瀏覽」選擇。 -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Button from './Button.svelte';

  type Props = {
    label: string;
    value: string;
    error?: string;
    /** 進行中的畫面換回表單時，把游標放回欄位 */
    focusOnMount?: boolean;
    onbrowse: () => void;
    /** 輸入後離開欄位或按 Enter 時 */
    onchange?: () => void;
  };

  let {
    label,
    value = $bindable(),
    error = '',
    focusOnMount = false,
    onbrowse,
    onchange
  }: Props = $props();
  const uid = $props.id();

  let input = $state<HTMLInputElement>();
  onMount(() => {
    if (focusOnMount) input?.focus();
  });
</script>

<div class={['tn-field', 'path-field', error && 'tn-field-error']}>
  <label for="path-{uid}">{label}</label>
  <span class="picker">
    <input
      bind:this={input}
      class="tn-input"
      id="path-{uid}"
      autocomplete="off"
      spellcheck="false"
      aria-invalid={error ? 'true' : undefined}
      aria-describedby={error ? `path-error-${uid}` : undefined}
      bind:value
      {onchange}
    />
    <Button onclick={onbrowse}>{t('common.browse')}</Button>
  </span>
  {#if error}<span class="tn-hint" id="path-error-{uid}">{error}</span>{/if}
</div>

<style>
  .path-field {
    width: auto;
  }
  label {
    font-size: 14px;
    font-weight: 500;
  }
  .picker {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  input {
    flex: 1;
    min-width: 0;
    font-family: var(--font-mono);
    font-size: 13px;
  }
  .picker :global(.tn-btn) {
    flex: none;
  }
</style>
