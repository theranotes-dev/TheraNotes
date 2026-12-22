<!--
  登入前各畫面的外框：淡紙色底、置中的面板、下方的語言切換與版本號（畫布 A8、A20 至 A25、A30、A31、A48）。
  step 有值時在面板上方顯示首次設定的三個步驟；4 表示三步都已完成（保存還原碼）。
-->
<script lang="ts">
  import { getVersion } from '@tauri-apps/api/app';
  import { onMount, type Snippet } from 'svelte';
  import { t, type MessageKey } from '#lib/i18n/index.svelte.ts';
  import LanguageSwitch from '#lib/ui/LanguageSwitch.svelte';
  import './auth.css';

  type Props = {
    step?: 1 | 2 | 3 | 4;
    /** 面板寬度（px）：登入 400、還原碼重設 440、首次設定 520 */
    width?: number;
    /** 登入頁的面板內距與間距略大（畫布 A8） */
    roomy?: boolean;
    children: Snippet;
  };

  let { step, width = 520, roomy = false, children }: Props = $props();

  const stepLabels: MessageKey[] = [
    'setup.step.welcome',
    'setup.step.location',
    'setup.step.password'
  ];

  let version = $state('');

  onMount(async () => {
    try {
      version = await getVersion();
    } catch {
      // 讀不到版本號時不顯示
    }
  });
</script>

<main class="auth">
  <div class="stack">
    {#if step}
      <ol class="stepper" aria-label={t('setup.steps')}>
        {#each stepLabels as label, index (label)}
          <li
            class={[index + 1 === step && 'current']}
            aria-current={index + 1 === step ? 'step' : undefined}
          >
            <span class={['badge', index < step && 'reached']}>
              {#if index + 1 < step}
                <svg viewBox="0 0 12 12" role="img" aria-label={t('setup.step.done')}>
                  <path d="M2.5 6.2l2.4 2.4 4.6-5" />
                </svg>
              {:else}
                {index + 1}
              {/if}
            </span>
            {t(label)}
          </li>
        {/each}
      </ol>
    {/if}
    <section class={['pane', roomy && 'roomy']} style:width="{width}px">
      {@render children()}
    </section>
    <div class={['foot', step && 'inline']}>
      <LanguageSwitch />
      {#if version}
        <span class="auth-cap">v{version}</span>
      {/if}
    </div>
  </div>
</main>

<style>
  .auth {
    position: fixed;
    inset: 0;
    z-index: 40;
    display: flex;
    overflow: auto;
    padding: 24px;
    box-sizing: border-box;
    background: var(--bg-subtle);
    color: var(--ink);
    font-family: var(--font-sans);
  }
  .stack {
    /* margin: auto 讓內容置中，視窗太小時仍可從頂端捲動 */
    margin: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 20px;
    max-width: 100%;
  }
  .pane {
    display: flex;
    flex-direction: column;
    gap: 16px;
    box-sizing: border-box;
    max-width: 100%;
    padding: 32px 36px 24px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-md);
  }
  .pane.roomy {
    padding: 36px 36px 28px;
    gap: 18px;
  }
  .foot {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 20px;
  }
  /* 首次設定時語言切換與版本號排成一列（畫布 A20） */
  .foot.inline {
    flex-direction: row;
    gap: 16px;
  }
  .stepper {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 13px;
    color: var(--ink-muted);
  }
  .stepper li {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .stepper li.current {
    color: var(--ink);
    font-weight: 700;
  }
  /* 步驟之間的連接線 */
  .stepper li + li::before {
    content: '';
    width: 28px;
    height: 1px;
    margin-right: 4px;
    background: var(--line-strong);
  }
  .badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    width: 22px;
    height: 22px;
    box-sizing: border-box;
    border-radius: 50%;
    border: 1px solid var(--line-strong);
    background: var(--bg-subtle);
    color: var(--ink-muted);
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 500;
    line-height: 1;
  }
  .badge.reached {
    background: var(--brand-strong);
    border-color: var(--brand-strong);
    color: var(--on-brand);
  }
  .badge svg {
    display: block;
    width: 12px;
    height: 12px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
