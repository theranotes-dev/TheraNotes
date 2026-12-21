import { describe, expect, it } from 'vitest';
import { passwordScore, strengthLevel } from './passwordStrength.ts';

describe('密碼強度', () => {
  it('沒有輸入時不顯示強度', () => {
    expect(passwordScore('')).toBe(0);
    expect(strengthLevel(0)).toBeNull();
  });

  it('短密碼與重複同一個字元都算弱', () => {
    expect(passwordScore('abc1')).toBe(1);
    expect(passwordScore('aaaaaaaaaaaaaaaaaaaa')).toBe(1);
    expect(strengthLevel(1)).toBe('weak');
  });

  it('越長、字元種類越多，強度越高', () => {
    expect(passwordScore('abcdefgh')).toBe(2);
    expect(passwordScore('abcdefgh12!')).toBe(3);
    expect(passwordScore('abcdefghijk1')).toBe(3);
    expect(passwordScore('Abcdefghijklmno1')).toBe(4);
    expect(strengthLevel(3)).toBe('good');
    expect(strengthLevel(4)).toBe('strong');
  });

  it('中文等非英數字元算一種字元', () => {
    expect(passwordScore('我的密碼很長很長喔')).toBe(2);
    expect(passwordScore('我的密碼很長abc123')).toBe(3);
  });
});
