// 把 docs/THIRD_PARTY_NOTICES.md 拆成可以顯示的段落。
// 只處理那份文件用到的寫法：標題、段落、表格與程式碼區塊。連結只留文字，畫面上不提供點擊。

export type NoticeBlock =
  | { kind: 'heading'; level: number; text: string }
  | { kind: 'paragraph'; text: string }
  | { kind: 'table'; header: string[]; rows: string[][] }
  | { kind: 'code'; text: string };

/** 拿掉行內的 Markdown 標記：連結留文字，反引號與網址的角括號去掉 */
export function plainText(source: string): string {
  return source
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replace(/<(https?:[^>]+)>/g, '$1')
    .replace(/`([^`]+)`/g, '$1')
    .trim();
}

function cells(line: string): string[] {
  return line.trim().replace(/^\|/, '').replace(/\|$/, '').split('|').map(plainText);
}

export function parseNotices(markdown: string): NoticeBlock[] {
  const blocks: NoticeBlock[] = [];
  const lines = markdown.replace(/\r\n/g, '\n').split('\n');
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    if (line.trim() === '') {
      i += 1;
    } else if (line.startsWith('```')) {
      const start = i + 1;
      i = start;
      while (i < lines.length && !lines[i].startsWith('```')) i += 1;
      blocks.push({ kind: 'code', text: lines.slice(start, i).join('\n') });
      i += 1;
    } else if (/^#+ /.test(line)) {
      const level = line.indexOf(' ');
      blocks.push({ kind: 'heading', level, text: plainText(line.slice(level)) });
      i += 1;
    } else if (line.startsWith('|')) {
      const table: string[] = [];
      while (i < lines.length && lines[i].startsWith('|')) table.push(lines[i++]);
      // 第二行是 | --- | --- |
      blocks.push({ kind: 'table', header: cells(table[0]), rows: table.slice(2).map(cells) });
    } else {
      const paragraph: string[] = [];
      while (i < lines.length && lines[i].trim() !== '' && !/^(#+ |\||```)/.test(lines[i])) {
        paragraph.push(lines[i++]);
      }
      blocks.push({ kind: 'paragraph', text: plainText(paragraph.join(' ')) });
    }
  }
  return blocks;
}
