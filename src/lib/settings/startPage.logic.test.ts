import { describe, expect, it } from 'vitest';
import { routeFromHash, startRoute } from './startPage.ts';

describe('上次離開的畫面', () => {
  it('認得各個主要畫面', () => {
    expect(routeFromHash('')).toEqual({ kind: 'today' });
    expect(routeFromHash('#/')).toEqual({ kind: 'today' });
    expect(routeFromHash('#/cases')).toEqual({ kind: 'cases' });
    expect(routeFromHash('#/cases/12')).toEqual({ kind: 'case', id: 12 });
    expect(routeFromHash('#/calendar')).toEqual({ kind: 'calendar' });
    expect(routeFromHash('#/settings')).toEqual({ kind: 'settings', section: 'general' });
    expect(routeFromHash('#/settings/backup')).toEqual({ kind: 'settings', section: 'backup' });
  });

  it('撰寫中的表單改回個案清單或該位個案的頁面', () => {
    expect(routeFromHash('#/cases/new')).toEqual({ kind: 'cases' });
    expect(routeFromHash('#/cases/12/edit')).toEqual({ kind: 'case', id: 12 });
    expect(routeFromHash('#/cases/12/records/new')).toEqual({ kind: 'case', id: 12 });
    expect(routeFromHash('#/cases/12/records/34')).toEqual({ kind: 'case', id: 12 });
  });

  it('不認得的網址不開啟', () => {
    expect(routeFromHash('#/cases/0')).toBeNull();
    expect(routeFromHash('#/cases/abc')).toBeNull();
    expect(routeFromHash('#/settings/unknown')).toBeNull();
    expect(routeFromHash('#/calendar/2026')).toBeNull();
    expect(routeFromHash('#/somewhere')).toBeNull();
  });
});

describe('開啟程式後顯示', () => {
  it('今日與個案不看上次的畫面', () => {
    expect(startRoute('today', '#/calendar')).toEqual({ kind: 'today' });
    expect(startRoute('cases', '#/calendar')).toEqual({ kind: 'cases' });
  });

  it('上次離開的畫面；沒有記錄或看不懂時開今日', () => {
    expect(startRoute('last', '#/cases/3/records/new')).toEqual({ kind: 'case', id: 3 });
    expect(startRoute('last', null)).toEqual({ kind: 'today' });
    expect(startRoute('last', '#/nowhere')).toEqual({ kind: 'today' });
  });
});
