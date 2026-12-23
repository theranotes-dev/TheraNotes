import { afterEach, describe, expect, it } from 'vitest';

import { dateDisplay } from '#lib/i18n/dateFormat.svelte.ts';
import type { Occurrence } from '#lib/today/schedule.ts';
import type { Case } from '#lib/types.ts';
import {
  filterClients,
  frequentTags,
  isSortBy,
  matchesQuery,
  nextWhen,
  sortClients,
  statusCounts
} from './clientList.ts';

function makeCase(id: number, fields: Partial<Case> = {}): Case {
  return {
    id,
    client_id: `T${String(id).padStart(3, '0')}`,
    name: `測試個案${id}`,
    identifier_no: '',
    case_status: '晤談中',
    case_tags: null,
    created_at: `2026-01-0${id} 10:00:00`,
    ...fields
  } as Case;
}

function at(caseId: number, date: string, time: string): Occurrence {
  return { caseId, date, time, duration: 50, moved: false };
}

describe('statusCounts', () => {
  it('固定列出五種狀態，沒有個案的狀態是 0', () => {
    const counts = statusCounts([makeCase(1), makeCase(2), makeCase(3, { case_status: '結案' })]);
    expect(counts).toEqual([
      { status: '晤談中', count: 2 },
      { status: '即將開案', count: 0 },
      { status: '結案', count: 1 },
      { status: '取消', count: 0 },
      { status: '轉介', count: 0 }
    ]);
  });

  it('舊資料的其他狀態排在後面', () => {
    const counts = statusCounts([makeCase(1, { case_status: '進行中' })]);
    expect(counts.at(-1)).toEqual({ status: '進行中', count: 1 });
    expect(counts).toHaveLength(6);
  });
});

describe('matchesQuery', () => {
  const item = makeCase(1, {
    name: '測試甲',
    client_id: 'AB115001',
    identifier_no: 'A223456721',
    case_tags: '#睡眠 #家庭'
  });

  it('找姓名、代號、身分證號與標籤，不分大小寫', () => {
    expect(matchesQuery(item, '試甲')).toBe(true);
    expect(matchesQuery(item, 'ab115')).toBe(true);
    expect(matchesQuery(item, 'a2234')).toBe(true);
    expect(matchesQuery(item, '睡眠')).toBe(true);
    expect(matchesQuery(item, '＃睡眠')).toBe(true);
    expect(matchesQuery(item, '＃＃睡眠')).toBe(true);
    expect(matchesQuery(item, '工作')).toBe(false);
  });

  it('以 # 開頭時只找標籤', () => {
    expect(matchesQuery(item, '#家')).toBe(true);
    expect(matchesQuery(item, '#測試')).toBe(false);
    expect(matchesQuery(item, '#')).toBe(true);
  });

  it('空白的關鍵字全部符合', () => {
    expect(matchesQuery(item, '   ')).toBe(true);
  });
});

describe('filterClients', () => {
  const cases = [
    makeCase(1, { name: '測試甲' }),
    makeCase(2, { name: '測試乙', case_status: '結案' }),
    makeCase(3, { name: '測試丙', case_status: '即將開案' })
  ];

  it('依選取的狀態篩選，可以選多個', () => {
    expect(filterClients(cases, '', ['晤談中']).map((c) => c.id)).toEqual([1]);
    expect(filterClients(cases, '', ['晤談中', '即將開案']).map((c) => c.id)).toEqual([1, 3]);
  });

  it('一個狀態都沒選就全部列出', () => {
    expect(filterClients(cases, '', [])).toHaveLength(3);
  });

  it('搜尋時不看狀態，結案的也找得到', () => {
    expect(filterClients(cases, '測試乙', ['晤談中']).map((c) => c.id)).toEqual([2]);
  });
});

describe('sortClients', () => {
  const cases = [
    makeCase(1, { name: '丙' }),
    makeCase(2, { name: '甲' }),
    makeCase(3, { name: '乙' }),
    makeCase(4, { name: '丁' })
  ];

  it('依下次晤談：有時間的依先後，沒有的排後面並依姓名', () => {
    const next = new Map<number, Occurrence | null>([
      [1, at(1, '2026-12-22', '13:00')],
      [2, null],
      [3, at(3, '2026-12-21', '19:00')],
      [4, null]
    ]);
    const sorted = sortClients(cases, 'nextSession', next);
    expect(sorted.slice(0, 2).map((c) => c.id)).toEqual([3, 1]);
    expect(
      sorted
        .slice(2)
        .map((c) => c.id)
        .sort()
    ).toEqual([2, 4]);
  });

  it('依建立日期：新的在前', () => {
    expect(sortClients(cases, 'createdAt', new Map()).map((c) => c.id)).toEqual([4, 3, 2, 1]);
  });

  it('依姓名排序不會改動原本的陣列', () => {
    const before = cases.map((c) => c.id);
    const sorted = sortClients(cases, 'name', new Map());
    expect(sorted).toHaveLength(4);
    expect(cases.map((c) => c.id)).toEqual(before);
  });
});

describe('nextWhen', () => {
  // 2026-12-21 是週一
  const now = new Date(2026, 11, 21, 10, 0);

  it('分成今天、本週、下週與更晚', () => {
    expect(nextWhen(at(1, '2026-12-21', '11:00'), now)?.kind).toBe('today');
    expect(nextWhen(at(1, '2026-12-24', '19:00'), now)?.kind).toBe('thisWeek');
    expect(nextWhen(at(1, '2026-12-27', '09:00'), now)?.kind).toBe('thisWeek');
    expect(nextWhen(at(1, '2026-12-29', '13:00'), now)?.kind).toBe('nextWeek');
    expect(nextWhen(at(1, '2027-01-05', '13:00'), now)?.kind).toBe('later');
  });

  it('沒有下一場時回傳 null', () => {
    expect(nextWhen(null, now)).toBeNull();
  });

  describe('每週從週日開始', () => {
    afterEach(() => {
      dateDisplay.weekStart = 1;
    });

    it('週日算下一週', () => {
      dateDisplay.weekStart = 0;
      expect(nextWhen(at(1, '2026-12-26', '09:00'), now)?.kind).toBe('thisWeek');
      expect(nextWhen(at(1, '2026-12-27', '09:00'), now)?.kind).toBe('nextWeek');
      expect(nextWhen(at(1, '2027-01-02', '09:00'), now)?.kind).toBe('nextWeek');
      expect(nextWhen(at(1, '2027-01-03', '09:00'), now)?.kind).toBe('later');
    });
  });
});

describe('isSortBy', () => {
  it('只接受已知的排序方式', () => {
    expect(isSortBy('name')).toBe(true);
    expect(isSortBy('other')).toBe(false);
    expect(isSortBy(null)).toBe(false);
  });
});

describe('frequentTags', () => {
  const cases = [
    makeCase(1, { case_tags: '#睡眠 #家庭' }),
    makeCase(2, { case_tags: '#睡眠 #工作壓力 #睡眠' }),
    makeCase(3, { case_tags: '#家庭 #睡眠' }),
    makeCase(4, { case_tags: null })
  ];

  it('依使用的個案數排序，同一位個案重複寫只算一次', () => {
    expect(frequentTags(cases, '')).toEqual(['睡眠', '家庭', '工作壓力']);
  });

  it('輸入 # 開頭的文字時只列出符合的標籤，排除已完全符合的', () => {
    expect(frequentTags(cases, '#家')).toEqual(['家庭']);
    // 注音輸入法打出來的是全形
    expect(frequentTags(cases, '＃家')).toEqual(['家庭']);
    expect(frequentTags(cases, '#家庭')).toEqual([]);
    expect(frequentTags(cases, '#')).toEqual(['睡眠', '家庭', '工作壓力']);
  });

  it('搜尋一般文字時不列出', () => {
    expect(frequentTags(cases, '測試')).toEqual([]);
  });

  it('最多列出指定的數量', () => {
    expect(frequentTags(cases, '', 2)).toEqual(['睡眠', '家庭']);
  });
});
