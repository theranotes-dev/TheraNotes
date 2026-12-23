// Ctrl F 搜尋行程：比對名稱、備註、日期與時間，重複的行程只列一次。只做計算，不讀資料，方便測試。
import { nearestOccurrence, occurrencesOn, type Occurrence } from './repeat.ts';
import type { CalendarEvent } from './week.ts';
import { datesOf, matchesDate, matchesTime, readWhen, type WhenQuery } from './whenQuery.ts';

/** 找到的文字與前後文；前後還有內容時加上「⋯」 */
export type NoteSnippet = { before: string; hit: string; after: string };
export type EventHit = {
  event: CalendarEvent;
  /** 重複的行程是今天起最近的一次，都結束了就是最後一次；搜尋日期時是那一天的那一次 */
  occurrence: Occurrence;
  /** 只在備註找到時才有；名稱符合時是 null */
  note: NoteSnippet | null;
  /** 名稱要標示的文字：搜尋的文字去掉日期與時間 */
  text: string;
  /** 是不是因為日期、時間符合而找到 */
  byDate: boolean;
  byTime: boolean;
};

// 前後各顯示幾個字，與紀錄的搜尋（src-tauri/src/search.rs）相同
const BEFORE = 12;
const AFTER = 18;

const squeeze = (text: string) => text.trim().replace(/\s+/g, ' ');
/** 比對用的小寫。一個字換成一個字，位置才對得回原文 */
const fold = (letter: string) => Array.from(letter.toLowerCase())[0] ?? letter;

function find(text: string, needle: string[]): NoteSnippet | null {
  const letters = Array.from(squeeze(text));
  const folded = letters.map(fold);
  const start = folded.findIndex((_, at) => needle.every((want, i) => folded[at + i] === want));
  if (start === -1) return null;
  const end = start + needle.length;
  const from = Math.max(0, start - BEFORE);
  const to = Math.min(letters.length, end + AFTER);
  return {
    before: (from > 0 ? '⋯' : '') + letters.slice(from, start).join(''),
    hit: letters.slice(start, end).join(''),
    after: letters.slice(end, to).join('') + (to < letters.length ? '⋯' : '')
  };
}

/** 符合日期與時間的那一次；沒有時是 null */
function occurrenceAt(event: CalendarEvent, when: WhenQuery, today: string): Occurrence | null {
  const { date, times } = when;
  const inTime = (item: Occurrence) => !times || matchesTime(times, item.start, item.end);
  if (!date) return nearestOccurrence(event, today, inTime);
  // 不重複的行程沒有寫年份也找得到，不限最近的那一年
  const single = event.repeat_rule === 'none';
  const days = single
    ? [event.event_date].filter((day) => matchesDate(date, day))
    : datesOf(date, today);
  const found = occurrencesOn(event, days)
    .filter(inTime)
    .sort((a, b) => `${a.date} ${a.start}`.localeCompare(`${b.date} ${b.start}`));
  return found.find((item) => item.date >= today) ?? found.at(-1) ?? null;
}

/** 名稱或備註有沒有這段文字；空白的文字一律符合 */
function findText(event: CalendarEvent, text: string): { note: NoteSnippet | null } | null {
  if (!text) return { note: null };
  const needle = Array.from(text).map(fold);
  if (find(event.title, needle)) return { note: null };
  const note = find(event.notes ?? '', needle);
  return note && { note };
}

/** 符合的行程：今天以後的在前（由近到遠），過去的在後（由近到遠）。以 # 開頭時只找標籤，不列行程 */
export function findEvents(events: CalendarEvent[], query: string, today: string): EventHit[] {
  const text = squeeze(query);
  if (!text || text.startsWith('#')) return [];
  const when = readWhen(text);
  const hits = events.flatMap((event): EventHit[] => {
    if (when) {
      const words = findText(event, when.text);
      const occurrence = words && occurrenceAt(event, when, today);
      if (occurrence) {
        const { date, times } = when;
        return [
          { event, occurrence, note: words.note, text: when.text, byDate: !!date, byTime: !!times }
        ];
      }
    }
    // 名稱或備註本身寫著「12/25」之類的文字
    const words = findText(event, text);
    const occurrence = words && nearestOccurrence(event, today);
    return occurrence
      ? [{ event, occurrence, note: words.note, text, byDate: false, byTime: false }]
      : [];
  });
  const stamp = ({ occurrence }: EventHit) => `${occurrence.date} ${occurrence.start}`;
  const upcoming = hits.filter(({ occurrence }) => occurrence.date >= today);
  const past = hits.filter(({ occurrence }) => occurrence.date < today);
  return [
    ...upcoming.sort((a, b) => stamp(a).localeCompare(stamp(b))),
    ...past.sort((a, b) => stamp(b).localeCompare(stamp(a)))
  ];
}
