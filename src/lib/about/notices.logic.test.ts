import { describe, expect, it } from 'vitest';
import source from '../../../docs/THIRD_PARTY_NOTICES.md?raw';
import { parseNotices, plainText } from './notices.ts';

describe('第三方授權聲明', () => {
  it('行內的標記只留文字', () => {
    expect(plainText('[Typst](https://typst.app/)（`src-tauri/fonts/`）')).toBe(
      'Typst（src-tauri/fonts/）'
    );
    expect(plainText('見 <https://example.org/a>。')).toBe('見 https://example.org/a。');
  });

  it('拆成標題、段落、表格與程式碼', () => {
    const blocks = parseNotices(
      '# 名稱\n\n第一行\n第二行\n\n| 元件 | 授權 |\n| --- | --- |\n| [A](x) | MIT |\n\n```\n原樣  保留\n\n空行也留\n```\n'
    );
    expect(blocks).toEqual([
      { kind: 'heading', level: 1, text: '名稱' },
      { kind: 'paragraph', text: '第一行 第二行' },
      { kind: 'table', header: ['元件', '授權'], rows: [['A', 'MIT']] },
      { kind: 'code', text: '原樣  保留\n\n空行也留' }
    ]);
  });

  it('實際的文件整份都認得，沒有留下 Markdown 標記', () => {
    const blocks = parseNotices(source);
    expect(blocks.filter((block) => block.kind === 'table').length).toBeGreaterThanOrEqual(2);
    for (const block of blocks) {
      if (block.kind === 'table') {
        for (const row of block.rows) {
          expect(row).toHaveLength(block.header.length);
          expect(row.join()).not.toMatch(/\]\(|`/);
        }
      } else if (block.kind !== 'code') {
        expect(block.text).not.toMatch(/\]\(|`|^\||^#/);
      }
    }
    const all = JSON.stringify(blocks);
    for (const name of ['SQLCipher', 'Typst', 'PDF.js', 'ZETETIC LLC', 'Noto Sans TC']) {
      expect(all).toContain(name);
    }
  });
});
