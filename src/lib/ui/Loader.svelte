<!--
  等待圖示（設計系統 tn-loader）：TheraNotes 標誌的鎖頭打開、鑰匙孔轉一圈。需要等待的地方一律用這個。
  label 會顯示在圖示下方（inline 時在右邊），也是螢幕閱讀器念出的文字。
  標誌顏色在深淺主題都固定，照設計系統的標誌規範寫死。
-->
<script lang="ts">
  type Props = {
    label?: string;
    size?: 'sm' | 'md' | 'lg';
    inline?: boolean;
    class?: string;
  };

  let { label, size = 'md', inline = false, class: extraClass = '' }: Props = $props();

  let className = $derived(
    [
      'tn-loader',
      size === 'sm' && 'tn-loader-sm',
      size === 'lg' && 'tn-loader-lg',
      inline && 'tn-loader-inline',
      extraClass
    ]
      .filter(Boolean)
      .join(' ')
  );
</script>

<div class={className} role="status">
  <svg viewBox="0 0 512 512" aria-hidden="true">
    <g class="tn-ld-body">
      <rect x="24" y="24" width="464" height="464" rx="108" fill="#C85243" />
      <path
        class="tn-ld-shackle"
        d="M 204 184 V 138 A 52 52 0 0 1 308 138 V 184"
        fill="none"
        stroke="#FDFBF7"
        stroke-width="26"
      />
      <g fill="#FDFBF7">
        <path
          d="M176 176H336A22 22 0 0 1 358 198V348A18 18 0 0 1 340 366H182A13 13 0 0 0 182 392H222V407H182A28 28 0 0 1 154 379V198A22 22 0 0 1 176 176Z"
        />
        <path d="M290 392H350.5A7.5 7.5 0 0 1 350.5 407H290Z" />
        <path class="tn-ld-ribbon" d="M235 376H277V436L256 420L235 436Z" />
      </g>
      <g class="tn-ld-spin">
        <g class="tn-ld-key" fill="#C85243">
          <circle cx="256" cy="248" r="24" />
          <path d="M244 264H268L275 308A6 6 0 0 1 269 314H243A6 6 0 0 1 237 308Z" />
        </g>
      </g>
    </g>
  </svg>
  {#if label}<span>{label}</span>{/if}
</div>
