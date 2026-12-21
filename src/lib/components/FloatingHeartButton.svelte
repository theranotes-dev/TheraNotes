<script lang="ts">
  interface Props {
    onClick?: () => void;
  }

  let { onClick }: Props = $props();
</script>

<button
  onclick={onClick}
  class="fixed bottom-8 right-8 w-16 h-16 bg-gradient-to-br from-brand-primary to-pink-500 rounded-full shadow-lg hover:shadow-xl transition-all duration-300 flex items-center justify-center group hover:scale-110 z-40 animate-bounce-slow"
  title="支持 TheraNotes"
>
  <svg
    class="w-8 h-8 text-white group-hover:scale-110 transition-transform duration-300"
    fill="currentColor"
    viewBox="0 0 24 24"
  >
    <path
      d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z"
    />
  </svg>

  <!-- Ripple effect -->
  <span
    class="absolute inset-0 rounded-full bg-white opacity-0 group-hover:opacity-20 transition-opacity duration-300"
  ></span>
</button>

<style>
  @keyframes bounce-slow {
    0%,
    100% {
      transform: translateY(0);
    }
    50% {
      transform: translateY(-10px);
    }
  }

  .animate-bounce-slow {
    animation: bounce-slow 2s ease-in-out infinite;
  }
</style>
