<!--
  PDF 的所有頁面，由上到下排列。捲到附近的頁面才畫，離開後放掉，頁數多時不會佔用大量記憶體。
  width 是每一頁顯示的寬度（px）。
-->
<script lang="ts">
  import { onDestroy } from 'svelte';

  import { t } from '#lib/i18n/index.svelte.ts';
  import type { PdfDocument } from './pdf.ts';

  type Props = { document: PdfDocument; width: number; onfailed: (error: unknown) => void };
  let { document: pdf, width, onfailed }: Props = $props();

  /** 單一畫布的像素上限；超過時降低解析度，避免系統的 WebView 畫不出來 */
  const MAX_PIXELS = 16_000_000;

  // 各頁的高寬比；還沒讀到的先用第一頁的
  let ratios = $state<number[]>([]);
  const canvases: HTMLCanvasElement[] = [];
  // 目前捲到附近的頁面
  let near = $state<Record<number, boolean>>({});
  // 每一頁已經畫好（或正在畫）的寬度，與進行中的繪製
  const requested = new Map<number, number>();
  const running = new Map<number, { cancel: () => void }>();
  let gone = false;

  $effect(() => {
    void pdf.getPage(1).then((page) => {
      const { width: w, height: h } = page.getViewport({ scale: 1 });
      ratios = Array.from({ length: pdf.numPages }, () => h / w);
    }, onfailed);
  });

  async function draw(index: number, target: number) {
    running.get(index)?.cancel();
    requested.set(index, target);
    try {
      const page = await pdf.getPage(index + 1);
      const canvas = canvases[index];
      if (gone || !canvas || requested.get(index) !== target) return;
      const natural = page.getViewport({ scale: 1 });
      ratios[index] = natural.height / natural.width;
      const height = target * ratios[index];
      const density = Math.min(
        window.devicePixelRatio || 1,
        Math.sqrt(MAX_PIXELS / (target * height))
      );
      const viewport = page.getViewport({ scale: (target / natural.width) * density });
      // 先畫在另一張畫布，完成後才換上，縮放時不會閃一下空白
      const next = document.createElement('canvas');
      next.width = Math.round(viewport.width);
      next.height = Math.round(viewport.height);
      const task = page.render({ canvas: next, viewport });
      running.set(index, task);
      await task.promise;
      if (gone || requested.get(index) !== target) return;
      canvas.width = next.width;
      canvas.height = next.height;
      canvas.getContext('2d')?.drawImage(next, 0, 0);
    } catch (error) {
      if (error instanceof Error && error.name === 'RenderingCancelledException') return;
      if (!gone) onfailed(error);
    }
  }

  $effect(() => {
    const target = width;
    for (const key of Object.keys(near)) {
      const index = Number(key);
      if (near[index] && requested.get(index) !== target) void draw(index, target);
    }
  });

  function release(index: number) {
    running.get(index)?.cancel();
    running.delete(index);
    requested.delete(index);
    const canvas = canvases[index];
    if (canvas) canvas.width = canvas.height = 0;
  }

  /** 記錄頁面有沒有捲到附近（上下各多留一個畫面） */
  function watch(node: HTMLElement, index: number) {
    const observer = new IntersectionObserver(
      (entries) => {
        const visible = entries[entries.length - 1].isIntersecting;
        if (Boolean(near[index]) === visible) return;
        near[index] = visible;
        if (!visible) release(index);
      },
      { root: node.closest('[data-scroller]'), rootMargin: '100% 0px' }
    );
    observer.observe(node);
    return { destroy: () => observer.disconnect() };
  }

  onDestroy(() => {
    gone = true;
    for (const task of running.values()) task.cancel();
  });
</script>

<div class="pages">
  {#each ratios as ratio, index (index)}
    <div
      class="page"
      style:width="{width}px"
      style:height="{width * ratio}px"
      role="img"
      aria-label={t('files.preview.page', { page: index + 1, total: ratios.length })}
      use:watch={index}
    >
      <canvas bind:this={canvases[index]}></canvas>
    </div>
  {/each}
</div>

<style>
  .pages {
    display: flex;
    /* 放大後比外層寬時不可被壓回來，否則左邊會超出捲動範圍 */
    flex: none;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    width: max-content;
    min-width: 100%;
  }
  .page {
    flex: none;
    border: 1px solid var(--line);
    background: #fff;
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
  }
</style>
