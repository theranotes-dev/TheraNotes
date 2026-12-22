<!-- 進度條（畫布 A46、A53）。value 是 0 到 100；沒有可靠的進度時不給，改以來回移動表示仍在進行。 -->
<script lang="ts">
  let { label, value }: { label: string; value?: number } = $props();
</script>

<div
  class="progress"
  role="progressbar"
  aria-label={label}
  aria-valuemin="0"
  aria-valuemax="100"
  aria-valuenow={value}
>
  <div
    class={{ sliding: value === undefined }}
    style:width={value === undefined ? null : `${value}%`}
  ></div>
</div>

<style>
  .progress {
    height: 6px;
    border-radius: 3px;
    background: var(--line);
    overflow: hidden;
  }
  .progress div {
    height: 100%;
    border-radius: 3px;
    background: var(--brand);
    transition: width 0.2s ease-out;
  }
  .progress .sliding {
    width: 40%;
    animation: slide 1.6s ease-in-out infinite alternate;
  }
  @keyframes slide {
    from {
      transform: translateX(0);
    }
    to {
      transform: translateX(150%);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .progress .sliding {
      width: 100%;
      animation: none;
      opacity: 0.5;
    }
  }
</style>
