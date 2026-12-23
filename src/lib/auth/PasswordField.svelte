<!--
  密碼欄位：標籤、輸入框、「顯示／隱藏」按鈕，需要時加上強度條（畫布 A8、A22、A32、A48）。
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { t } from '#lib/i18n/index.svelte.ts';
  import { passwordScore, strengthLevel } from './passwordStrength.ts';

  type Props = {
    label: string;
    value?: string;
    error?: string;
    /** 顯示「顯示／隱藏」按鈕 */
    toggle?: boolean;
    /** 顯示強度條（設定新密碼時） */
    strength?: boolean;
    /** 畫面出現時把游標放進這個欄位 */
    focusOnMount?: boolean;
    autocomplete?: 'current-password' | 'new-password';
    disabled?: boolean;
  };

  let {
    label,
    value = $bindable(''),
    error,
    toggle = false,
    strength = false,
    focusOnMount = false,
    autocomplete = 'current-password',
    disabled = false
  }: Props = $props();

  const uid = $props.id();
  const inputId = `password-${uid}`;
  const messageId = `${inputId}-message`;

  let input = $state<HTMLInputElement>();
  let visible = $state(false);
  let score = $derived(passwordScore(value));
  let level = $derived(strengthLevel(score));

  onMount(() => {
    if (focusOnMount) input?.focus();
  });

  /** 讓外層在驗證失敗後把游標放回來並選取內容 */
  export function focus() {
    input?.focus();
    input?.select();
  }
</script>

<div class={['tn-field', error && 'tn-field-error']}>
  <label class="label" for={inputId}>{label}</label>
  <span class="input-row">
    <input
      bind:this={input}
      class="tn-input"
      id={inputId}
      type={visible ? 'text' : 'password'}
      bind:value
      {autocomplete}
      {disabled}
      spellcheck="false"
      autocapitalize="off"
      aria-invalid={error ? 'true' : undefined}
      aria-describedby={error ? messageId : undefined}
    />
    {#if toggle}
      <button
        class="tn-btn"
        type="button"
        aria-pressed={visible}
        aria-controls={inputId}
        {disabled}
        onclick={() => (visible = !visible)}
      >
        {visible ? t('password.hide') : t('password.show')}
      </button>
    {/if}
  </span>
  {#if strength && level}
    <span class="strength">
      {#each [1, 2, 3, 4] as segment (segment)}
        <span class={['segment', segment <= score && (score >= 3 ? 'good' : 'low')]}></span>
      {/each}
      <span class="auth-cap level" role="status">
        {t('password.strength', { level: t(`password.strength.${level}`) })}
      </span>
    </span>
  {/if}
  {#if error}
    <span class="tn-hint" id={messageId} role="alert">{error}</span>
  {/if}
</div>

<style>
  .label {
    font-size: 14px;
    font-weight: 500;
  }
  .input-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .input-row .tn-input {
    flex: 1;
    min-width: 0;
  }
  /* Windows（WebView2）會在密碼欄裡加上自己的眼睛圖示，與「顯示」按鈕重複 */
  .tn-input::-ms-reveal {
    display: none;
  }
  .input-row .tn-btn {
    flex: none;
  }
  .strength {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 2px;
  }
  .segment {
    flex: 1;
    height: 4px;
    border-radius: 2px;
    background: var(--line);
  }
  .segment.good {
    background: var(--success);
  }
  .segment.low {
    background: var(--ink-muted);
  }
  .level {
    flex: none;
  }
  .tn-field > .tn-hint {
    font-size: 13px;
    font-weight: 400;
  }
</style>
