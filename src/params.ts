// 網址參數的檢查（SvelteKit 的 param matcher）。不符合的網址會交給錯誤頁。
import { defineParams } from '@sveltejs/kit/params';
import { SETTINGS_SECTIONS, type SettingsSection } from '#lib/settingsSections.ts';

export const params = defineParams({
  /** 個案編號：只接受正整數 */
  integer: (param: string) => (/^[1-9]\d*$/.test(param) ? Number(param) : undefined),
  /** 設定頁的分類 */
  settingsSection: (param: string) =>
    (SETTINGS_SECTIONS as readonly string[]).includes(param)
      ? (param as SettingsSection)
      : undefined
});
