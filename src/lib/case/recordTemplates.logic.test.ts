import { describe, expect, it } from 'vitest';
import { mentionsClient, unusedName, withTemplate } from './recordTemplates.ts';

describe('套用範本', () => {
  it('欄位沒有文字時直接填入', () => {
    expect(withTemplate('', '晤談內容：')).toBe('晤談內容：');
    expect(withTemplate(' \n', '晤談內容：')).toBe('晤談內容：');
  });
  it('已有文字時接在後面，中間空一行', () => {
    expect(withTemplate('談到睡眠。', '後續計畫：')).toBe('談到睡眠。\n\n後續計畫：');
    expect(withTemplate('談到睡眠。\n\n\n', '後續計畫：')).toBe('談到睡眠。\n\n後續計畫：');
  });
  it('範本這一欄沒有文字時不改變原本的內容', () => {
    expect(withTemplate('談到睡眠。\n', '')).toBe('談到睡眠。\n');
    expect(withTemplate('', '  ')).toBe('');
  });
});

describe('內容是否含有個案的姓名或代號', () => {
  const client = { name: '測試甲', client_id: 'T001' };
  it('姓名或代號出現就提醒，不分大小寫', () => {
    expect(mentionsClient('測試甲談到工作。', client)).toBe(true);
    expect(mentionsClient('代號 t001', client)).toBe(true);
    expect(mentionsClient('晤談內容：', client)).toBe(false);
  });
  it('只有一個字或沒有填的不檢查', () => {
    expect(mentionsClient('1. 主訴', { name: '測試甲', client_id: '1' })).toBe(false);
    expect(mentionsClient('主訴', { name: '測試甲', client_id: null })).toBe(false);
    expect(mentionsClient('主訴', { name: ' ', client_id: '' })).toBe(false);
  });
});

it('新範本的名稱不與現有的重複', () => {
  expect(unusedName('新範本', [])).toBe('新範本');
  expect(unusedName('新範本', [{ name: '新範本' }, { name: '新範本 2' }])).toBe('新範本 3');
});
