<!--
  附件清單每列最左邊的圖示。圖片捲到看得見時才讀出內容，縮成小圖後就放掉原圖；
  其他類型、讀不到或還沒讀完時顯示檔案圖示。
-->
<script module lang="ts">
  /** 縮圖的邊長（px），畫的時候用兩倍，高解析度螢幕才清楚 */
  const SIZE = 40;
  /** 太大的圖片不做縮圖，避免一次讀太多內容 */
  const MAX_BYTES = 20 * 1024 * 1024;

  // 一次只讀一張，清單很長時不會同時把許多原圖放進記憶體
  let queue: Promise<unknown> = Promise.resolve();
</script>

<script lang="ts">
  import { untrack } from 'svelte';

  import { imageUrl, kindOf, readAttachment, type Attachment } from './attachments.ts';

  let { item }: { item: Attachment } = $props();

  let holder = $state<HTMLElement>();
  let source = $state('');

  const wanted = $derived(
    kindOf(item.fileName) === 'image' && item.size !== null && item.size <= MAX_BYTES
  );

  async function draw(target: Attachment): Promise<string> {
    const url = imageUrl(target, await readAttachment(target));
    try {
      const image = new Image();
      image.src = url;
      await image.decode();
      const canvas = document.createElement('canvas');
      canvas.width = canvas.height = SIZE * 2;
      const side = Math.min(image.naturalWidth, image.naturalHeight);
      canvas
        .getContext('2d')
        ?.drawImage(
          image,
          (image.naturalWidth - side) / 2,
          (image.naturalHeight - side) / 2,
          side,
          side,
          0,
          0,
          canvas.width,
          canvas.height
        );
      return canvas.toDataURL('image/png');
    } finally {
      URL.revokeObjectURL(url);
    }
  }

  // 清單每次重新讀取都是新的物件，只有換成另一份附件時才重畫
  const reference = $derived(item.reference);
  $effect(() => {
    void reference;
    const target = untrack(() => item);
    source = '';
    if (!wanted || !holder || typeof IntersectionObserver === 'undefined') return;
    let gone = false;
    const observer = new IntersectionObserver((entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      observer.disconnect();
      queue = queue.then(async () => {
        if (gone) return;
        try {
          const drawn = await draw(target);
          if (!gone) source = drawn;
        } catch (error) {
          console.error('讀取縮圖失敗:', error);
        }
      });
    });
    observer.observe(holder);
    return () => {
      gone = true;
      observer.disconnect();
    };
  });
</script>

<span class="thumbnail" class:picture={wanted} bind:this={holder}>
  {#if source}
    <img src={source} alt="" />
  {:else}
    <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true">
      <path d="M7 3.5h7l4 4v13H7zM14 3.5v4h4" />
    </svg>
  {/if}
</span>

<style>
  .thumbnail {
    display: grid;
    place-content: center;
    flex: none;
    width: 40px;
    height: 40px;
    color: var(--ink-muted);
  }
  .picture {
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
    box-sizing: border-box;
  }
  img {
    display: block;
    width: 38px;
    height: 38px;
    object-fit: cover;
  }
</style>
