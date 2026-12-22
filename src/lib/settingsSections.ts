/** 設定頁的分類，順序即畫面上的順序。新介面的設定頁（#75）會再加分類。 */
export const SETTINGS_SECTIONS = ['general', 'appearance', 'sidebar', 'form', 'backup'] as const;
export type SettingsSection = (typeof SETTINGS_SECTIONS)[number];
