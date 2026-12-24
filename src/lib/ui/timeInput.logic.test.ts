import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  digitOf,
  eraseTime,
  partText,
  readTime,
  stepTime,
  systemTimeFieldWorks,
  typeDigit,
  writeTime,
  type TimeState
} from './timeInput.ts';

const at = (value: string, part: TimeState['part'] = 'hour'): TimeState => ({
  ...readTime(value),
  part,
  first: null
});
const type = (digits: string, from: TimeState = at('')) =>
  [...digits].reduce((state, digit) => typeDigit(state, Number(digit)), from);

afterEach(() => vi.restoreAllMocks());

describe('連續打數字', () => {
  it.each([
    ['1550', '15:50'],
    ['0905', '09:05'],
    ['0000', '00:00'],
    ['2359', '23:59'],
    // 3 到 9 開頭的只會是一位數
    ['930', '09:30'],
    // 25 點不存在，所以是 2 點 50 分
    ['250', '02:50'],
    ['1', '01:00'],
    ['15', '15:00'],
    ['155', '15:05'],
    ['157', '15:07'],
    // 打錯了接著重打「分」
    ['155530', '15:30']
  ])('%s 是 %s', (digits, expected) => {
    expect(writeTime(type(digits))).toBe(expected);
  });

  it('原本有時間時，打滿「時」才換到「分」，沒有打的部分不變', () => {
    expect(type('1', at('16:30'))).toMatchObject({ hour: 1, minute: 30, part: 'hour' });
    expect(type('15', at('16:30'))).toMatchObject({ hour: 15, minute: 30, part: 'minute' });
    expect(writeTime(type('45', at('16:30', 'minute')))).toBe('16:45');
  });

  it('還沒填時，就算在「分」也從「時」開始', () => {
    expect(writeTime(type('1550', at('', 'minute')))).toBe('15:50');
  });
});

describe('其他按鍵', () => {
  it('上下鍵加減一，到底會繞回去；還沒填時從 9 點開始', () => {
    expect(writeTime(stepTime(at('23:10'), 1))).toBe('00:10');
    expect(writeTime(stepTime(at('00:10'), -1))).toBe('23:10');
    expect(writeTime(stepTime(at('10:59', 'minute'), 1))).toBe('10:00');
    expect(writeTime(stepTime(at(''), -1))).toBe('09:00');
  });

  it('Backspace 先清「分」，再退到「時」，最後清空', () => {
    let state = eraseTime(at('15:50', 'minute'));
    expect(state).toMatchObject({ hour: 15, minute: 0, part: 'minute' });
    state = eraseTime(state);
    expect(state).toMatchObject({ hour: 15, minute: 0, part: 'hour' });
    state = eraseTime(state);
    expect(writeTime(state)).toBe('');
    expect(partText(state, 'hour')).toBe('--');
  });

  it('注音鍵盤按數字時 key 是注音符號，改看按鍵的位置', () => {
    expect(digitOf({ key: 'ㄅ', code: 'Digit1' })).toBe(1);
    expect(digitOf({ key: 'Process', code: 'Numpad7' })).toBe(7);
    expect(digitOf({ key: '5', code: '' })).toBe(5);
    expect(digitOf({ key: 'ㄆ', code: 'KeyQ' })).toBeNull();
    expect(digitOf({ key: 'F1', code: 'F1' })).toBeNull();
  });
});

describe('讀取', () => {
  it.each([
    ['14:00', '14:00'],
    ['9:05', '09:05'],
    ['14:00:00', '14:00'],
    ['', ''],
    [null, ''],
    ['25:00', ''],
    ['下午', '']
  ])('%s', (value, expected) => {
    expect(writeTime(readTime(value))).toBe(expected);
  });
});

it.each([
  [
    'Windows 的 WebView2',
    '537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143',
    true
  ],
  ['Mac 的 WKWebView', '605.1.15 (KHTML, like Gecko)', false],
  ['Linux 的 WebKitGTK', '605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15', false]
])('%s 能不能用內建的時間欄位', (_name, engine, expected) => {
  vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(`Mozilla/5.0 (X) AppleWebKit/${engine}`);
  expect(systemTimeFieldWorks()).toBe(expected);
});
