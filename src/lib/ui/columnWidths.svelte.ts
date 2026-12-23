// 各欄的寬度（主側欄、個案清單、摘要、參考資料、行事曆右欄）。拖曳邊緣調整，見 ColumnResizer.svelte。
// 存在這台電腦的 localStorage：合適的寬度依螢幕而定，不跟著資料庫走。

type Column = {
  /** 原本的寬度（px），點兩下邊緣時恢復 */
  usual: number;
  min: number;
  max: number;
  /** 同一列的其他內容至少要留多寬；視窗變窄時欄位自動縮回，但不會比 floor（預設是 usual）更窄 */
  rest: number;
  floor?: number;
  /** 往哪個方向拖會變寬：在內容左邊的欄位往右 */
  grows: 'right' | 'left';
  /** 視窗至少多寬才並排；更窄時一次只顯示一欄或上下排列，不能調整 */
  from: number;
};

export const COLUMNS = {
  sidebar: { usual: 220, min: 200, max: 360, rest: 800, grows: 'right', from: 0 },
  clientList: { usual: 340, min: 240, max: 520, rest: 480, grows: 'right', from: 1181 },
  // 視窗較窄時的個案清單，寬度另外記，不影響寬畫面時的寬度
  clientListNarrow: {
    usual: 280,
    min: 240,
    max: 520,
    rest: 496,
    floor: 240,
    grows: 'right',
    from: 761
  },
  summary: { usual: 320, min: 260, max: 520, rest: 444, grows: 'left', from: 0 },
  reference: { usual: 430, min: 320, max: 720, rest: 440, grows: 'left', from: 1180 },
  calendarSide: { usual: 280, min: 240, max: 440, rest: 560, grows: 'left', from: 1041 }
} as const satisfies Record<string, Column>;
export type ColumnName = keyof typeof COLUMNS;

const STORAGE_KEY = 'theranotes.columnWidths';

export function clampWidth(name: ColumnName, width: number): number {
  const { min, max } = COLUMNS[name];
  return Math.round(Math.max(min, Math.min(max, width)));
}

/** 只留下認得的欄位與合理的寬度 */
function read(): Partial<Record<ColumnName, number>> {
  const widths: Partial<Record<ColumnName, number>> = {};
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}');
    if (typeof saved !== 'object' || saved === null) return widths;
    for (const name of Object.keys(COLUMNS) as ColumnName[]) {
      const width = (saved as Record<string, unknown>)[name];
      if (typeof width === 'number' && Number.isFinite(width)) {
        widths[name] = clampWidth(name, width);
      }
    }
  } catch (error) {
    console.error('讀取各欄寬度失敗:', error);
  }
  return widths;
}

/** 調整過的寬度；沒調整過的欄位不在裡面 */
const widths = $state<Partial<Record<ColumnName, number>>>(read());

export const columnWidth = (name: ColumnName): number => widths[name] ?? COLUMNS[name].usual;

/** 視窗放不下時最多縮到多窄 */
export const floorOf = (name: ColumnName): number => {
  const { usual, floor }: Column = COLUMNS[name];
  return floor ?? usual;
};

/** 寫給 CSS 的寬度：視窗放不下時縮回，百分比是相對於這一列 */
export function columnCss(name: ColumnName): string {
  return `min(${columnWidth(name)}px, max(${floorOf(name)}px, 100% - ${COLUMNS[name].rest}px))`;
}

/** 拖曳中先顯示，放開時再呼叫 saveColumnWidths */
export function setColumnWidth(name: ColumnName, width: number) {
  const next = clampWidth(name, width);
  if (next === COLUMNS[name].usual) delete widths[name];
  else widths[name] = next;
}

export function saveColumnWidths() {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(widths));
  } catch (error) {
    console.error('儲存各欄寬度失敗:', error);
  }
}
