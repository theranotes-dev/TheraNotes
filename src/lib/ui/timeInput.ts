// 時間欄位的打字規則（TimeField.svelte 用）。只做計算，方便測試。
//
// 欄位分成「時」與「分」兩格。打數字時由正在修改的那一格接手，打滿就換下一格，
// 所以連續打 1550 是 15:50、打 930 是 09:30。

export type TimePart = 'hour' | 'minute';

export type TimeState = {
  /** null 是還沒填。時間沒有只填一半的狀態：填了「時」，「分」就是 00 */
  hour: number | null;
  minute: number;
  part: TimePart;
  /** 這一格剛打的第一個數字，還可以接第二個；null 表示下一個數字重新開始 */
  first: number | null;
};

const pad = (value: number) => String(value).padStart(2, '0');

/** 14:00 或 14:00:00；其他寫法與空白都當成沒填 */
export function readTime(value: string | null | undefined): {
  hour: number | null;
  minute: number;
} {
  const [, hour, minute] = /^(\d{1,2}):(\d{2})/.exec(value ?? '') ?? [];
  if (!hour || Number(hour) > 23 || Number(minute) > 59) return { hour: null, minute: 0 };
  return { hour: Number(hour), minute: Number(minute) };
}

export function writeTime({ hour, minute }: Pick<TimeState, 'hour' | 'minute'>): string {
  return hour === null ? '' : `${pad(hour)}:${pad(minute)}`;
}

/** 顯示在格子裡的文字 */
export function partText(state: TimeState, part: TimePart): string {
  return state.hour === null ? '--' : pad(part === 'hour' ? state.hour : state.minute);
}

/** 按下的數字；不是數字鍵時是 null。注音鍵盤按 1 時 key 是「ㄅ」，所以看按鍵的位置 */
export function digitOf({ key, code }: Pick<KeyboardEvent, 'key' | 'code'>): number | null {
  if (/^\d$/.test(key)) return Number(key);
  const digit = /^(?:Digit|Numpad)(\d)$/.exec(code)?.[1];
  return digit === undefined ? null : Number(digit);
}

export function typeDigit(state: TimeState, digit: number): TimeState {
  // 還沒填時一律從「時」開始
  if (state.part === 'hour' || state.hour === null) {
    const { first } = state.part === 'hour' ? state : { first: null };
    if (first === null) {
      // 3 到 9 開頭的只會是一位數，直接換到「分」
      return digit > 2
        ? { ...state, hour: digit, part: 'minute', first: null }
        : { ...state, hour: digit, part: 'hour', first: digit };
    }
    const hour = first * 10 + digit;
    if (hour <= 23) return { ...state, hour, part: 'minute', first: null };
    // 25 不是時間：2 是「時」，5 是「分」的開頭（250 就是 02:50）
    return typeDigit({ ...state, part: 'minute', first: null }, digit);
  }
  if (state.first !== null) return { ...state, minute: state.first * 10 + digit, first: null };
  return { ...state, minute: digit, first: digit <= 5 ? digit : null };
}

/** 上下鍵：加減一，到底會繞回去。還沒填時從早上九點開始 */
export function stepTime(state: TimeState, step: 1 | -1): TimeState {
  if (state.hour === null) return { hour: 9, minute: 0, part: 'hour', first: null };
  return state.part === 'hour'
    ? { ...state, hour: (state.hour + step + 24) % 24, first: null }
    : { ...state, minute: (state.minute + step + 60) % 60, first: null };
}

/** Backspace 與 Delete：「分」先變回 00，再退到「時」；在「時」就清空 */
export function eraseTime(state: TimeState): TimeState {
  if (state.part === 'hour' || state.hour === null) {
    return { hour: null, minute: 0, part: 'hour', first: null };
  }
  return state.minute === 0
    ? { ...state, part: 'hour', first: null }
    : { ...state, minute: 0, first: null };
}

/**
 * 瀏覽器內建的時間欄位能不能用。Mac 的 WebKit 不行：輸入法是注音時按數字沒有反應，
 * 打得快時數字還會跑到別的位置。Windows（Chromium）的沒有這些問題，而且可以按圖示挑選。
 * 兩者以引擎的版本號區分：Chromium 固定是 AppleWebKit/537.36，WebKit 是 605 以後。
 */
export function systemTimeFieldWorks(): boolean {
  const version = /AppleWebKit\/([\d.]+)/.exec(navigator.userAgent)?.[1];
  return !version || version === '537.36';
}
