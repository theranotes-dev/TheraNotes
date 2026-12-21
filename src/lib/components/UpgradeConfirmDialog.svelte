<script lang="ts">
  // 升級舊版資料庫前的確認視窗。登入頁與首次設定共用。
  import { t } from '#lib/i18n/index.svelte.ts';

  let {
    isUpgrading = false,
    onConfirm,
    onCancel
  }: {
    isUpgrading?: boolean;
    onConfirm: () => void;
    onCancel: () => void;
  } = $props();
</script>

<div
  class="fixed inset-0 bg-black bg-opacity-50 z-[60] flex items-center justify-center p-4"
  role="dialog"
  aria-modal="true"
  aria-labelledby="upgrade-dialog-title"
>
  <div class="bg-cream-50 rounded-xl shadow-2xl max-w-md w-full border border-warm-gray-300 p-6">
    <h3 id="upgrade-dialog-title" class="text-xl font-bold text-warm-gray-900 mb-2">
      {t('upgradeDialog.title')}
    </h3>
    <p class="text-sm text-warm-gray-700 mb-4">
      {t('upgradeDialog.intro')}
    </p>

    <div class="bg-cream-200 p-4 rounded-lg border border-warm-gray-200 mb-6">
      <ul class="text-sm text-warm-gray-700 space-y-2">
        <li>{t('upgradeDialog.noOldVersion')}</li>
        <li>{t('upgradeDialog.keepsOriginal')}</li>
      </ul>
    </div>

    <div class="space-y-3">
      <button
        onclick={onConfirm}
        disabled={isUpgrading}
        class="w-full px-4 py-3 bg-brand-primary hover:bg-brand-primary-dark text-white font-semibold rounded-lg transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
      >
        {isUpgrading ? t('upgradeDialog.upgrading') : t('upgradeDialog.confirm')}
      </button>
      <button
        onclick={onCancel}
        disabled={isUpgrading}
        class="w-full px-4 py-3 bg-white hover:bg-cream-100 text-warm-gray-600 font-medium rounded-lg border border-warm-gray-300 transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
      >
        {t('common.cancel')}
      </button>
    </div>
  </div>
</div>
