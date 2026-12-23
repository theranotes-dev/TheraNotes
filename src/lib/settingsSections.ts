/** 設定頁的分類，順序即畫面上的順序。 */
export const SETTINGS_SECTIONS = [
  'general',
  'appearance',
  'sidebar',
  'form',
  'templates',
  'backup',
  'shortcuts'
] as const;
export type SettingsSection = (typeof SETTINGS_SECTIONS)[number];
