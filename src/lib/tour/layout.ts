// 導覽的版面計算：要標示的範圍，與說明卡片放在哪裡。只做計算，沒有畫面。

export type Box = { left: number; top: number; width: number; height: number };
export type Size = { width: number; height: number };
export type Side = 'right' | 'below' | 'left' | 'above';
/** inside：放在標示範圍的正中央，用在很大的範圍（行事曆） */
export type Place = Side | 'inside';

export type CardPosition = {
  left: number;
  top: number;
  /** 指向標示範圍的小箭頭：在卡片的哪一邊、離該邊起點多遠；沒有箭頭時是 null */
  arrow: { edge: 'left' | 'top' | 'right' | 'bottom'; at: number } | null;
};

/** 標示的外框離視窗邊緣至少這麼遠，線條才看得到 */
const EDGE = 6;
/** 卡片離視窗邊緣 */
const MARGIN = 16;
/** 卡片離標示範圍 */
const GAP = 18;
/** 箭頭是轉了 45 度的 14px 方塊 */
const ARROW = 14;
/** 箭頭預設離卡片上緣、左緣多遠（畫布的數值） */
const ARROW_FROM_TOP = 31;
const ARROW_FROM_LEFT = 32;
/** 標示的範圍很高時（個案清單），箭頭指向離頂端這麼遠的位置，不指向正中央 */
const TALL = 150;

const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(value, max));

/** 包住所有項目、四周各留 pad 的範圍，超出視窗的部分裁掉；完全看不到時是 null */
export function spotOf(boxes: Box[], pad: number, view: Size): Box | null {
  const visible = boxes.filter((box) => box.width > 0 && box.height > 0);
  if (visible.length === 0) return null;
  const left = Math.max(EDGE, Math.min(...visible.map((box) => box.left)) - pad);
  const top = Math.max(EDGE, Math.min(...visible.map((box) => box.top)) - pad);
  const right = Math.min(
    view.width - EDGE,
    Math.max(...visible.map((box) => box.left + box.width)) + pad
  );
  const bottom = Math.min(
    view.height - EDGE,
    Math.max(...visible.map((box) => box.top + box.height)) + pad
  );
  if (right <= left || bottom <= top) return null;
  return { left, top, width: right - left, height: bottom - top };
}

/** 圓角矩形的 SVG 路徑 */
export function roundedPath({ left, top, width, height }: Box, radius: number): string {
  const r = Math.min(radius, width / 2, height / 2);
  const w = width - 2 * r;
  const h = height - 2 * r;
  return (
    `M${left + r} ${top}h${w}a${r} ${r} 0 0 1 ${r} ${r}v${h}a${r} ${r} 0 0 1 ${-r} ${r}` +
    `h${-w}a${r} ${r} 0 0 1 ${-r} ${-r}v${-h}a${r} ${r} 0 0 1 ${r} ${-r}z`
  );
}

/**
 * 說明卡片的位置：先試指定的一邊，放不下就換另一邊，都放不下時疊在標示範圍的中央。
 * indent 是放在下方時，卡片左緣往右縮多少。
 */
export function placeCard(
  spot: Box | null,
  card: Size,
  view: Size,
  place: Place,
  indent = 0
): CardPosition {
  const maxLeft = Math.max(MARGIN, view.width - card.width - MARGIN);
  const maxTop = Math.max(MARGIN, view.height - card.height - MARGIN);
  if (!spot) {
    return {
      left: clamp((view.width - card.width) / 2, 0, maxLeft),
      top: clamp((view.height - card.height) / 2, 0, maxTop),
      arrow: null
    };
  }
  const right = spot.left + spot.width;
  const bottom = spot.top + spot.height;

  function beside(edge: 'left' | 'right', left: number): CardPosition | null {
    if (left < MARGIN || left > maxLeft) return null;
    const target = spot!.top + Math.min(spot!.height / 2, TALL);
    const top = clamp(target - ARROW_FROM_TOP - ARROW / 2, MARGIN, maxTop);
    const at = clamp(target - top - ARROW / 2, ARROW, card.height - 2 * ARROW);
    return { left, top, arrow: { edge, at } };
  }

  function stacked(edge: 'top' | 'bottom', top: number): CardPosition | null {
    if (top < MARGIN || top > maxTop) return null;
    const left = clamp(spot!.left + indent, MARGIN, maxLeft);
    const usual = left + ARROW_FROM_LEFT + ARROW / 2;
    // 標示的範圍很窄，或卡片被推離原位時，箭頭改指向它的中央
    const target = usual > spot!.left && usual < right ? usual : spot!.left + spot!.width / 2;
    const at = clamp(target - left - ARROW / 2, ARROW, card.width - 2 * ARROW);
    return { left, top, arrow: { edge, at } };
  }

  const options: Record<Side, () => CardPosition | null> = {
    right: () => beside('left', right + GAP),
    below: () => stacked('top', bottom + GAP),
    left: () => beside('right', spot.left - GAP - card.width),
    above: () => stacked('bottom', spot.top - GAP - card.height)
  };
  if (place !== 'inside') {
    for (const side of [place, 'right', 'below', 'left', 'above'] as const) {
      const position = options[side]();
      if (position) return position;
    }
  }
  return {
    left: clamp(spot.left + (spot.width - card.width) / 2, MARGIN, maxLeft),
    top: clamp(spot.top + (spot.height - card.height) / 2, MARGIN, maxTop),
    arrow: null
  };
}
