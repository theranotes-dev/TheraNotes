// 由搜尋的文字讀出日期與時間，例如「12/25」「2026-12-25」「12月」「13:00」「下午2點 督導」。
// 只做計算，不讀資料，方便測試。
import { parseDateText } from '#lib/i18n/format.ts';
import { addDays, minutesOfDay, parseYmd, toYmd } from '#lib/today/schedule.ts';

/** year 是 null 表示沒有寫年份；day 是 null 表示整個月 */
export type DateQuery = { year: number | null; month: number; day: number | null };
/** 從零點起算的分鐘數，不含 to */
export type TimeSpan = { from: number; to: number };
export type WhenQuery = {
  date: DateQuery | null;
  /** 符合其中一段即可：「2點」沒有寫上午或下午，兩個都算 */
  times: TimeSpan[] | null;
  /** 日期與時間以外的文字 */
  text: string;
};

// 前後不能接著英數字或分隔符號，才不會把代號或電話的一部分當成日期
const HEAD = '(?<![A-Za-z0-9/.:-])';
const TAIL = '(?![A-Za-z0-9/:-])';
const pattern = (body: string) => new RegExp(HEAD + body + TAIL, 'i');

const FULL_DATE = pattern(
  '(?:民國\\s*)?(\\d{2,4})\\s*[-/.年]\\s*(\\d{1,2})\\s*[-/.月]\\s*(\\d{1,2})\\s*[日號]?'
);
const COMPACT_DATE = pattern('(\\d{7,8})');
const YEAR_MONTH = pattern(
  '(?:民國\\s*)?(?:(\\d{3,4})\\s*[-/.]|(\\d{2,4})\\s*年)\\s*(\\d{1,2})\\s*(?:月份?)?'
);
const MONTH_DAY = pattern('(\\d{1,2})\\s*[-/月]\\s*(\\d{1,2})\\s*[日號]?');
const MONTH = pattern('(\\d{1,2})\\s*月份?');

const MORNING = '凌晨|早上|上午';
const AFTERNOON = '中午|下午|晚上';
const CLOCK =
  `(?:(${MORNING}|${AFTERNOON})\\s*)?(\\d{1,2})` +
  '(?::(\\d{2})(?::\\d{2})?|\\s*[點时時](?:\\s*(半)|\\s*(\\d{1,2})\\s*分)?)\\s*(am|pm)?';
const TIME_RANGE = pattern(`${CLOCK}\\s*[-–—~至到]\\s*${CLOCK}`);
const TIME = pattern(CLOCK);

function readDate(value: string): { date: DateQuery; found: string } | null {
  const full = FULL_DATE.exec(value) ?? COMPACT_DATE.exec(value);
  if (full) {
    const ymd = parseDateText(full[2] ? `${full[1]}/${full[2]}/${full[3]}` : full[1]);
    if (!ymd) return null;
    const [year, month, day] = ymd.split('-').map(Number);
    return { date: { year, month, day }, found: full[0] };
  }
  const yearMonth = YEAR_MONTH.exec(value);
  if (yearMonth) {
    const ymd = parseDateText(`${yearMonth[1] ?? yearMonth[2]}/${yearMonth[3]}/1`);
    if (!ymd) return null;
    const [year, month] = ymd.split('-').map(Number);
    return { date: { year, month, day: null }, found: yearMonth[0] };
  }
  const monthDay = MONTH_DAY.exec(value);
  if (monthDay) {
    const [month, day] = [Number(monthDay[1]), Number(monthDay[2])];
    // 2024 是閏年，2 月 29 日也算
    return parseDateText(`2024/${month}/${day}`)
      ? { date: { year: null, month, day }, found: monthDay[0] }
      : null;
  }
  const month = MONTH.exec(value);
  return month && Number(month[1]) >= 1 && Number(month[1]) <= 12
    ? { date: { year: null, month: Number(month[1]), day: null }, found: month[0] }
    : null;
}

/** 一個時間可能的意思。寫到分的是那一分鐘，只寫「2點」的是整個小時 */
function readClock(parts: (string | undefined)[]): TimeSpan[] {
  const [period = '', hourText, colon, half, minuteText, suffix = ''] = parts;
  const hour = Number(hourText);
  const minute = half ? 30 : Number(colon ?? minuteText ?? 0);
  if (hour > 23 || minute > 59) return [];
  const pm = suffix.toLowerCase() === 'pm' || new RegExp(AFTERNOON).test(period);
  const am = suffix.toLowerCase() === 'am' || new RegExp(MORNING).test(period);
  let hours = [hour];
  if (pm && hour < 12) hours = [hour + 12];
  else if (am && hour === 12) hours = [0];
  else if (!pm && !am && colon === undefined && hour >= 1 && hour < 12) hours = [hour, hour + 12];
  const length = colon === undefined && !half && minuteText === undefined ? 60 : 1;
  return hours.map((value) => ({
    from: value * 60 + minute,
    to: value * 60 + minute + length
  }));
}

function readTimes(value: string): { times: TimeSpan[]; found: string } | null {
  const range = TIME_RANGE.exec(value);
  if (range) {
    const starts = readClock(range.slice(1, 7));
    const ends = readClock(range.slice(7, 13));
    // 「下午2點到4點」：後面沒寫的跟著前面，取開始之後最近的
    const times = starts.flatMap(({ from }) => {
      const end = ends.map((item) => item.from).find((to) => to > from);
      return end === undefined ? [] : [{ from, to: end }];
    });
    return times.length > 0 ? { times, found: range[0] } : null;
  }
  const single = TIME.exec(value);
  if (!single) return null;
  const times = readClock(single.slice(1, 7));
  return times.length > 0 ? { times, found: single[0] } : null;
}

/** 讀出日期與時間；兩個都沒有時是 null。全形的數字與冒號也可以 */
export function readWhen(query: string): WhenQuery | null {
  let rest = query.normalize('NFKC');
  const time = readTimes(rest);
  if (time) rest = rest.replace(time.found, ' ');
  const date = readDate(rest);
  if (date) rest = rest.replace(date.found, ' ');
  if (!time && !date) return null;
  return {
    date: date?.date ?? null,
    times: time?.times ?? null,
    text: rest.trim().replace(/\s+/g, ' ')
  };
}

export function matchesDate(query: DateQuery, ymd: string): boolean {
  const [year, month, day] = ymd.split('-').map(Number);
  return (
    (query.year === null || query.year === year) &&
    query.month === month &&
    (query.day === null || query.day === day)
  );
}

/** 重複的行程要看哪幾天：沒有寫年份時，取離今天最近的那一次 */
export function datesOf(query: DateQuery, today: string): string[] {
  const now = parseYmd(today) ?? new Date();
  // 2 月 29 日最多要往前後找幾年
  const years =
    query.year === null
      ? Array.from({ length: 17 }, (_, index) => now.getFullYear() - 8 + index)
      : [query.year];
  const choices = years.flatMap((year) => {
    const first = new Date(year, query.month - 1, query.day ?? 1);
    if (first.getMonth() !== query.month - 1) return [];
    const middle = query.day === null ? addDays(first, 14) : first;
    return [{ first, distance: Math.abs(middle.getTime() - now.getTime()) }];
  });
  if (choices.length === 0) return [];
  const { first } = choices.reduce((best, item) => (item.distance < best.distance ? item : best));
  if (query.day !== null) return [toYmd(first)];
  const count = new Date(first.getFullYear(), query.month, 0).getDate();
  return Array.from({ length: count }, (_, index) => toYmd(addDays(first, index)));
}

/** 這段時間裡行程正在進行；開始的那一刻也算 */
export function matchesTime(times: TimeSpan[], start: string, end: string): boolean {
  const from = minutesOfDay(start);
  if (from === null) return false;
  const to = Math.max(minutesOfDay(end) ?? 0, from + 1);
  return times.some((item) => from < item.to && to > item.from);
}
