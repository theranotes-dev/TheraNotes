<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import type { TourStep } from '#lib/types.ts';
  import { scrollBehavior } from '#lib/appearance/display.svelte.ts';

  interface Props {
    steps: TourStep[];
    isOpen: boolean;
    onComplete?: () => void;
    onSkip?: () => void;
    onAction?: (action: any) => void;
  }

  let { steps, isOpen, onComplete, onSkip, onAction }: Props = $props();

  let currentStepIndex = $state(0);
  let highlightElement = $state<HTMLElement | null>(null);
  let currentHighlightClass: string | null = null;
  let scrollTimeout: ReturnType<typeof setTimeout> | null = null;
  let tooltipPosition = $state({ top: 0, left: 0 });

  let currentStep = $derived(steps[currentStepIndex]);
  let isLastStep = $derived(currentStepIndex === steps.length - 1);
  let isFirstStep = $derived(currentStepIndex === 0);

  function cancelScrollTimeout() {
    if (scrollTimeout !== null) {
      clearTimeout(scrollTimeout);
      scrollTimeout = null;
    }
  }

  function clearHighlight() {
    if (highlightElement) {
      if (currentHighlightClass) {
        highlightElement.classList.remove(currentHighlightClass);
      }
      highlightElement = null;
    }
    currentHighlightClass = null;
  }

  function applyHighlight(element: HTMLElement, step: TourStep) {
    if (!isOpen || step !== currentStep) return;

    clearHighlight();

    highlightElement = element;
    currentHighlightClass = step.highlightClass ?? null;
    if (currentHighlightClass) {
      element.classList.add(currentHighlightClass);
    }

    const rect = element.getBoundingClientRect();

    // 計算提示卡片位置
    const tooltipWidth = 400;
    const tooltipHeight = 250;
    const padding = 20;

    let top = rect.bottom + padding;
    let left = rect.left;

    switch (step.placement) {
      case 'top':
        top = rect.top - tooltipHeight - padding;
        break;
      case 'bottom':
        top = rect.bottom + padding;
        break;
      case 'left':
        top = rect.top;
        left = rect.left - tooltipWidth - padding;
        break;
      case 'right':
        top = rect.top;
        left = rect.right + padding;

        if (left + tooltipWidth + padding > window.innerWidth) {
          const leftSide = rect.left - tooltipWidth - padding;
          if (leftSide >= padding) {
            left = leftSide;
          } else {
            left = rect.left;
            top = rect.bottom + padding;
          }
        }
        break;
      case 'center':
        top = window.innerHeight / 2 - tooltipHeight / 2;
        left = window.innerWidth / 2 - tooltipWidth / 2;
        break;
    }

    top = Math.max(padding, Math.min(top, window.innerHeight - tooltipHeight - padding));
    left = Math.max(padding, Math.min(left, window.innerWidth - tooltipWidth - padding));

    tooltipPosition = { top, left };
  }

  // 根據步驟索引取得延遲時間
  function getStepDelay(stepIndex: number): number {
    // 步驟 1~4 (索引 0~3): 50ms
    if (stepIndex >= 0 && stepIndex <= 3) {
      return 50;
    }
    // 步驟 5 (索引 4): 600ms
    if (stepIndex === 4) {
      return 600;
    }
    // 步驟 6~7 (索引 5~6): 400ms
    if (stepIndex >= 5 && stepIndex <= 6) {
      return 400;
    }
    // 步驟 8~11 (索引 7~10): 200ms
    if (stepIndex >= 7 && stepIndex <= 10) {
      return 200;
    }
    // 預設值
    return 200;
  }

  // 計算高亮元素位置和提示卡片位置
  function updatePosition() {
    if (!currentStep || !isOpen) return;

    cancelScrollTimeout();

    const step = currentStep;
    const stepIndex = currentStepIndex;
    const element = document.querySelector(step.selector);
    if (element instanceof HTMLElement) {
      if (step.placement !== 'center') {
        clearHighlight();
        element.scrollIntoView({ behavior: scrollBehavior(), block: 'center' });

        const delay = getStepDelay(stepIndex);
        scrollTimeout = setTimeout(() => {
          if (!isOpen || currentStep !== step) return;
          applyHighlight(element, step);
          scrollTimeout = null;
        }, delay);
      } else {
        applyHighlight(element, step);
      }
    } else {
      cancelScrollTimeout();
      clearHighlight();
      tooltipPosition = {
        top: window.innerHeight / 2 - 125,
        left: window.innerWidth / 2 - 200
      };
    }
  }

  // 下一步
  function nextStep() {
    if (isLastStep) {
      completeTour();
    } else {
      currentStepIndex++;
    }
  }

  // 上一步
  function prevStep() {
    if (!isFirstStep) {
      currentStepIndex--;
    }
  }

  // 跳過導覽
  function skipTour() {
    cancelScrollTimeout();
    clearHighlight();
    currentStepIndex = 0;
    onSkip?.();
  }

  // 完成導覽
  function completeTour() {
    cancelScrollTimeout();
    clearHighlight();
    currentStepIndex = 0;
    onComplete?.();
  }

  // 鍵盤導航
  function handleKeydown(event: KeyboardEvent) {
    // 上面有對話框時（例如升級後詢問舊附件），按鍵是給對話框的
    if (!isOpen || document.querySelector('dialog[open]')) return;

    switch (event.key) {
      case 'ArrowRight':
      case 'Enter':
        event.preventDefault();
        nextStep();
        break;
      case 'ArrowLeft':
        event.preventDefault();
        prevStep();
        break;
      case 'Escape':
        event.preventDefault();
        skipTour();
        break;
    }
  }

  // 監聽步驟變化，更新位置
  $effect(() => {
    if (isOpen && currentStep) {
      // 執行步驟動作（如果有）
      if (currentStep.action && onAction) {
        onAction(currentStep.action);
      }

      // 使用 setTimeout 確保 DOM 已更新
      setTimeout(updatePosition, 100);
    }
  });

  $effect(() => {
    if (!isOpen) {
      cancelScrollTimeout();
      clearHighlight();
    }
  });

  // 監聽視窗大小變化
  onMount(() => {
    window.addEventListener('resize', updatePosition);
    window.addEventListener('keydown', handleKeydown);

    return () => {
      cancelScrollTimeout();
      clearHighlight();
      window.removeEventListener('resize', updatePosition);
      window.removeEventListener('keydown', handleKeydown);
    };
  });

  onDestroy(() => {
    cancelScrollTimeout();
    clearHighlight();
  });
</script>

{#if isOpen}
  <!-- 遮罩層 -->
  <div class="tour-overlay">
    <!-- 高亮區域 -->
    {#if highlightElement}
      <div
        class="tour-spotlight"
        style="
          top: {highlightElement.getBoundingClientRect().top - 8}px;
          left: {highlightElement.getBoundingClientRect().left - 8}px;
          width: {highlightElement.getBoundingClientRect().width + 16}px;
          height: {highlightElement.getBoundingClientRect().height + 16}px;
        "
      ></div>
    {/if}

    <!-- 提示卡片 -->
    <div
      class="tour-tooltip"
      style="top: {tooltipPosition.top}px; left: {tooltipPosition.left}px;"
      onclick={(e) => e.stopPropagation()}
    >
      <!-- 步驟指示器 -->
      <div class="tour-progress">
        <div class="tour-progress-bar">
          <div
            class="tour-progress-fill"
            style="width: {((currentStepIndex + 1) / steps.length) * 100}%"
          ></div>
        </div>
        <span class="tour-step-counter">{currentStepIndex + 1} / {steps.length}</span>
      </div>

      <!-- 標題 -->
      <h3 class="tour-title">{currentStep.title}</h3>

      <!-- 描述 -->
      <p class="tour-description">{currentStep.description}</p>

      <!-- 按鈕區 -->
      <div class="tour-actions">
        <button class="tour-btn tour-btn-skip" onclick={skipTour}> 跳過導覽 </button>

        <div class="tour-nav-buttons">
          {#if !isFirstStep}
            <button class="tour-btn tour-btn-secondary" onclick={prevStep}> 上一步 </button>
          {/if}

          <button class="tour-btn tour-btn-primary" onclick={nextStep}>
            {isLastStep ? '完成' : '下一步'}
          </button>
        </div>
      </div>

      <!-- 鍵盤提示 -->
      <div class="tour-keyboard-hint">使用 ← → 方向鍵導航 | Esc 跳過</div>
    </div>
  </div>
{/if}

<style>
  .tour-overlay {
    position: fixed;
    inset: 0;
    background-color: rgba(0, 0, 0, 0.6);
    z-index: 9999;
    animation: fadeIn 0.3s ease-out;
  }

  .tour-spotlight {
    position: fixed;
    background-color: transparent;
    border: 3px solid #d4a574;
    border-radius: 8px;
    box-shadow:
      0 0 0 9999px rgba(0, 0, 0, 0.6),
      0 0 20px rgba(212, 165, 116, 0.5);
    pointer-events: none;
    z-index: 10000;
    animation: pulse 2s ease-in-out infinite;
  }

  @keyframes pulse {
    0%,
    100% {
      border-color: #d4a574;
      box-shadow:
        0 0 0 9999px rgba(0, 0, 0, 0.6),
        0 0 20px rgba(212, 165, 116, 0.5);
    }
    50% {
      border-color: #e5c29f;
      box-shadow:
        0 0 0 9999px rgba(0, 0, 0, 0.6),
        0 0 30px rgba(212, 165, 116, 0.8);
    }
  }

  .tour-tooltip {
    position: fixed;
    width: 400px;
    max-width: 90vw;
    background: linear-gradient(135deg, #f9f5f0 0%, #faf7f2 100%);
    border: 2px solid #e5d5c5;
    border-radius: 12px;
    padding: 24px;
    box-shadow: 0 8px 32px rgba(0, 0, 0, 0.3);
    z-index: 10001;
    animation: slideIn 0.3s ease-out;
  }

  @keyframes fadeIn {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  @keyframes slideIn {
    from {
      opacity: 0;
      transform: translateY(-20px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  .tour-progress {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 16px;
  }

  .tour-progress-bar {
    flex: 1;
    height: 6px;
    background-color: #e5d5c5;
    border-radius: 3px;
    overflow: hidden;
  }

  .tour-progress-fill {
    height: 100%;
    background: linear-gradient(90deg, #d4a574 0%, #e5c29f 100%);
    transition: width 0.3s ease-out;
  }

  .tour-step-counter {
    font-size: 0.875rem;
    font-weight: 600;
    color: #6b5d52;
    white-space: nowrap;
  }

  .tour-title {
    font-size: 1.5rem;
    font-weight: 700;
    color: #3d3229;
    margin-bottom: 12px;
    line-height: 1.3;
  }

  .tour-description {
    font-size: 1rem;
    color: #6b5d52;
    line-height: 1.6;
    margin-bottom: 20px;
  }

  .tour-actions {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    margin-bottom: 12px;
  }

  .tour-nav-buttons {
    display: flex;
    gap: 8px;
  }

  .tour-btn {
    padding: 10px 20px;
    border-radius: 8px;
    font-size: 0.875rem;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.2s ease;
    border: none;
    outline: none;
  }

  .tour-btn:focus {
    outline: 2px solid #d4a574;
    outline-offset: 2px;
  }

  .tour-btn-primary {
    background: linear-gradient(135deg, #d4a574 0%, #e5c29f 100%);
    color: #fff;
    box-shadow: 0 2px 8px rgba(212, 165, 116, 0.3);
  }

  .tour-btn-primary:hover {
    background: linear-gradient(135deg, #c39563 0%, #d4b18e 100%);
    box-shadow: 0 4px 12px rgba(212, 165, 116, 0.4);
    transform: translateY(-1px);
  }

  .tour-btn-secondary {
    background-color: #e5d5c5;
    color: #6b5d52;
  }

  .tour-btn-secondary:hover {
    background-color: #d4c4b4;
  }

  .tour-btn-skip {
    background-color: transparent;
    color: #8b7d72;
    padding: 10px 16px;
  }

  .tour-btn-skip:hover {
    background-color: rgba(0, 0, 0, 0.05);
    color: #6b5d52;
  }

  .tour-keyboard-hint {
    text-align: center;
    font-size: 0.75rem;
    color: #8b7d72;
    font-style: italic;
  }

  .tour-inline-highlight {
    position: relative;
    outline: 3px solid rgba(212, 165, 116, 0.8);
    outline-offset: 6px;
    border-radius: 10px;
    transition:
      outline 0.2s ease,
      color 0.2s ease;
    color: #c07a35 !important;
  }

  @media (max-width: 640px) {
    .tour-tooltip {
      width: 90vw;
      padding: 20px;
    }

    .tour-title {
      font-size: 1.25rem;
    }

    .tour-description {
      font-size: 0.875rem;
    }

    .tour-actions {
      flex-direction: column;
      gap: 8px;
    }

    .tour-nav-buttons {
      width: 100%;
    }

    .tour-btn {
      flex: 1;
    }

    .tour-btn-skip {
      width: 100%;
    }
  }
</style>
