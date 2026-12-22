import { describe, expect, it } from 'vitest';
import { activeNavItem } from './navigation.ts';

describe('activeNavItem', () => {
  it('依目前的頁面標出側欄項目', () => {
    expect(activeNavItem('/')).toBe('today');
    expect(activeNavItem('/about')).toBe('about');
    expect(activeNavItem('/cases')).toBe('cases');
    expect(activeNavItem('/cases/[id=integer]')).toBe('cases');
    expect(activeNavItem('/calendar')).toBe('calendar');
  });

  it('設定頁的備份與加密對應側欄自己的項目，其他分類對應設定', () => {
    const settings = '/settings/[[section=settingsSection]]';
    expect(activeNavItem(settings, 'backup')).toBe('backup');
    expect(activeNavItem(settings, 'general')).toBe('settings');
    expect(activeNavItem(settings, 'form')).toBe('settings');
    expect(activeNavItem(settings)).toBe('settings');
  });

  it('找不到頁面時不標任何項目', () => {
    expect(activeNavItem(null)).toBeNull();
  });
});
