<script lang="ts">
  import GeneralSettings from './settings/GeneralSettings.svelte';
  import BackupSettings from './settings/BackupSettings.svelte';
  import FormSettings from './settings/FormSettings.svelte';

  let {
    isOpen = $bindable(false),
    isFirstRun = false,
    activeTab = $bindable<'general' | 'backup' | 'form'>('general')
  } = $props();
  const dialogTitleId = `settings-dialog-title-${Math.random().toString(36).slice(2)}`;

  function handleOverlayKey(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      closeSettings();
      return;
    }

    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      closeSettings();
    }
  }

  function closeSettings() {
    isOpen = false;
    // 重置 tab 為預設值
    activeTab = 'general';
  }
</script>

{#if isOpen}
  <div
    class="fixed inset-0 bg-black bg-opacity-50 z-50 flex items-center justify-center p-4"
    role="button"
    tabindex="0"
    onclick={(event) => {
      if (event.target === event.currentTarget) {
        closeSettings();
      }
    }}
    onkeydown={handleOverlayKey}
  >
    <div
      class="settings-modal bg-cream-50 rounded-xl shadow-2xl max-w-4xl w-full max-h-[90vh] flex flex-col border border-warm-gray-300"
      role="dialog"
      aria-modal="true"
      aria-labelledby={dialogTitleId}
      tabindex="-1"
    >
      <!-- Header -->
      <div class="p-6 border-b border-warm-gray-300">
        <div class="flex items-center justify-between">
          <h2
            id={dialogTitleId}
            class="text-2xl font-bold text-warm-gray-900 flex items-center gap-2"
          >
            <svg
              class="w-6 h-6 text-brand-primary"
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
            >
              <path
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="2"
                d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z"
              ></path>
              <path
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="2"
                d="M15 12a3 3 0 11-6 0 3 3 0 016 0z"
              ></path>
            </svg>
            設定
          </h2>
          <button
            onclick={closeSettings}
            class="text-warm-gray-500 hover:text-warm-gray-700"
            title="關閉"
            aria-label="關閉設定"
          >
            <svg class="w-6 h-6" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="2"
                d="M6 18L18 6M6 6l12 12"
              ></path>
            </svg>
          </button>
        </div>

        <!-- Tab Navigation -->
        {#if !isFirstRun}
          <div class="flex gap-2 mt-6">
            <button
              onclick={() => (activeTab = 'general')}
              class="px-4 py-2 rounded-lg text-sm font-medium transition-colors {activeTab ===
              'general'
                ? 'bg-brand-primary text-white'
                : 'bg-cream-100 text-warm-gray-700 hover:bg-cream-200'}"
            >
              一般設定
            </button>
            <button
              onclick={() => (activeTab = 'backup')}
              class="px-4 py-2 rounded-lg text-sm font-medium transition-colors {activeTab ===
              'backup'
                ? 'bg-brand-primary text-white'
                : 'bg-cream-100 text-warm-gray-700 hover:bg-cream-200'}"
            >
              備份與還原
            </button>
            <button
              onclick={() => (activeTab = 'form')}
              class="px-4 py-2 rounded-lg text-sm font-medium transition-colors {activeTab ===
              'form'
                ? 'bg-brand-primary text-white'
                : 'bg-cream-100 text-warm-gray-700 hover:bg-cream-200'}"
            >
              表單欄位
            </button>
          </div>
        {/if}
      </div>

      <!-- Tab Content -->
      <div class="flex-1 overflow-y-auto p-6 settings-content">
        {#if activeTab === 'general' || isFirstRun}
          <div class="settings-panel settings-panel-general">
            <GeneralSettings {isFirstRun} />
          </div>
        {:else if activeTab === 'backup'}
          <div class="settings-panel settings-panel-backup">
            <BackupSettings />
          </div>
        {:else if activeTab === 'form'}
          <div class="settings-panel settings-panel-form">
            <FormSettings />
          </div>
        {/if}
      </div>

      <!-- Footer -->
      {#if !isFirstRun}
        <div class="p-6 border-t border-warm-gray-300">
          <div class="flex justify-end">
            <button
              onclick={closeSettings}
              class="px-6 py-3 bg-warm-gray-200 hover:bg-warm-gray-300 text-warm-gray-800 font-medium rounded-lg transition-colors duration-200"
            >
              關閉
            </button>
          </div>
        </div>
      {/if}
    </div>
  </div>
{/if}
