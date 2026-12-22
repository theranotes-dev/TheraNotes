import { describe, expect, it } from 'vitest';
import { placeCard, roundedPath, spotOf } from './layout.ts';

// 畫布 A57 至 A62 的視窗與卡片大小
const view = { width: 1440, height: 900 };
const card = { width: 360, height: 190 };

describe('說明卡片的位置', () => {
  it('與畫布的六個步驟相同', () => {
    const today = { left: 240, top: 116, width: 828, height: 360 };
    expect(placeCard(today, card, view, 'below', 24)).toEqual({
      left: 264,
      top: 494,
      arrow: { edge: 'top', at: 32 }
    });

    const cases = { left: 220, top: 36, width: 340, height: 856 };
    expect(placeCard(cases, card, view, 'right')).toEqual({
      left: 578,
      top: 148,
      arrow: { edge: 'left', at: 31 }
    });

    const newCase = { left: 429, top: 50, width: 116, height: 52 };
    expect(placeCard(newCase, card, view, 'right')).toEqual({
      left: 563,
      top: 38,
      arrow: { edge: 'left', at: 31 }
    });

    const calendar = { left: 238, top: 127, width: 928, height: 694 };
    expect(placeCard(calendar, card, view, 'inside')).toEqual({ left: 522, top: 379, arrow: null });

    const search = { left: 246, top: 42, width: 532, height: 52 };
    expect(placeCard(search, card, view, 'below')).toEqual({
      left: 246,
      top: 112,
      arrow: { edge: 'top', at: 32 }
    });

    const backup = { left: 6, top: 245, width: 207, height: 86 };
    expect(placeCard(backup, card, view, 'right')).toEqual({
      left: 231,
      top: 250,
      arrow: { edge: 'left', at: 31 }
    });
  });

  it('指定的一邊放不下時換另一邊，箭頭仍指向標示的範圍', () => {
    const nearRight = { left: 700, top: 50, width: 116, height: 52 };
    const small = { width: 900, height: 700 };
    const below = placeCard(nearRight, card, small, 'right');
    expect(below).toEqual({ left: 524, top: 120, arrow: { edge: 'top', at: 227 } });
    // 箭頭的中央落在範圍的中央
    expect(below.left + below.arrow!.at + 7).toBe(758);

    const nearBottom = { left: 6, top: 620, width: 207, height: 74 };
    const beside = placeCard(nearBottom, card, small, 'right');
    expect(beside.left).toBe(231);
    expect(beside.top + card.height).toBeLessThanOrEqual(small.height - 16);
    expect(beside.top + beside.arrow!.at + 7).toBe(657);
  });

  it('四邊都放不下時疊在範圍中央，不超出視窗', () => {
    const tall = { left: 240, top: 60, width: 540, height: 630 };
    const position = placeCard(tall, card, { width: 800, height: 700 }, 'below');
    expect(position).toEqual({ left: 330, top: 280, arrow: null });
  });

  it('找不到標示的範圍時放在視窗中央', () => {
    expect(placeCard(null, card, view, 'right')).toEqual({ left: 540, top: 355, arrow: null });
  });
});

describe('標示的範圍', () => {
  it('包住所有項目，並留出邊距', () => {
    const boxes = [
      { left: 12, top: 251, width: 195, height: 37 },
      { left: 12, top: 288, width: 195, height: 37 }
    ];
    expect(spotOf(boxes, 6, view)).toEqual({ left: 6, top: 245, width: 207, height: 86 });
  });

  it('超出視窗的部分裁掉，完全在視窗外或沒有顯示時不標示', () => {
    expect(spotOf([{ left: 220, top: 0, width: 340, height: 900 }], 0, view)).toEqual({
      left: 220,
      top: 6,
      width: 340,
      height: 888
    });
    expect(spotOf([{ left: 220, top: 950, width: 340, height: 100 }], 6, view)).toBeNull();
    expect(spotOf([{ left: 0, top: 0, width: 0, height: 0 }], 6, view)).toBeNull();
    expect(spotOf([], 6, view)).toBeNull();
  });

  it('圓角不超過高度的一半', () => {
    expect(roundedPath({ left: 0, top: 0, width: 100, height: 20 }, 26)).toBe(
      'M10 0h80a10 10 0 0 1 10 10v0a10 10 0 0 1 -10 10h-80a10 10 0 0 1 -10 -10v0a10 10 0 0 1 10 -10z'
    );
  });
});
