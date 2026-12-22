import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
let progressHandler: ((event: { payload: unknown }) => void) | null = null;

vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/api/event', () => ({
  listen: async (_name: string, handler: (event: { payload: unknown }) => void) => {
    progressHandler = handler;
    return () => undefined;
  }
}));

import { resetLegacyAttachmentMoveForTests } from '#lib/legacyAttachments.ts';
import { toasts } from '#lib/ui/toast.svelte.ts';
import LegacyAttachmentMove from './LegacyAttachmentMove.svelte';

type Report = Record<string, unknown>;
let finish: (report: Report) => void;
let answers: Record<string, () => unknown>;

function report(overrides: Report = {}): Report {
  return {
    imported: 0,
    missing: 0,
    failed: 0,
    originals: 0,
    askToDelete: false,
    reportUnmoved: false,
    folder: '/data/attachments',
    ...overrides
  };
}

const commands = () => invoke.mock.calls.map(([name]) => name);

beforeEach(() => {
  resetLegacyAttachmentMoveForTests();
  answers = {};
  invoke.mockReset();
  invoke.mockImplementation((name: string) => {
    if (name === 'import_legacy_attachments') {
      return new Promise<Report>((resolve) => (finish = resolve));
    }
    return Promise.resolve(answers[name]?.() ?? null);
  });
  vi.spyOn(console, 'error').mockImplementation(() => undefined);
});

afterEach(() => vi.useRealTimers());

async function start() {
  render(LegacyAttachmentMove);
  await waitFor(() => expect(commands()).toContain('import_legacy_attachments'));
}

describe('舊版附件移入', () => {
  it('需要一點時間時顯示進度，不能關閉', async () => {
    await start();
    progressHandler?.({ payload: { done: 23, total: 38 } });

    const dialog = await screen.findByRole('dialog', { name: '正在匯入附件' });
    expect(dialog).toHaveTextContent('23 / 38 個檔案');
    expect(dialog).toHaveTextContent('原資料夾內的檔案不會被更動。');
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '61');
    expect(screen.queryByRole('button')).not.toBeInTheDocument();

    finish(report({ imported: 38 }));
    await waitFor(() => expect(screen.queryByText('正在匯入附件')).not.toBeInTheDocument());
  });

  it('很快做完、沒有要詢問的事時什麼都不顯示', async () => {
    await start();
    progressHandler?.({ payload: { done: 0, total: 1 } });
    finish(report({ missing: 1 }));
    await new Promise((resolve) => setTimeout(resolve, 350));
    expect(screen.queryByText('正在匯入附件')).not.toBeInTheDocument();
    expect(document.querySelector('dialog[open]')).toBeNull();
  });

  it('清除舊檔案後顯示清除的數量', async () => {
    answers.delete_legacy_attachment_originals = () => 38;
    await start();
    finish(report({ imported: 38, originals: 38, askToDelete: true }));

    const dialog = await screen.findByRole('alertdialog', { name: '附件已移入資料庫' });
    expect(dialog).toHaveTextContent('38 個附件已完整移入');
    expect(dialog).toHaveTextContent('/data/attachments');
    expect(dialog).toHaveTextContent('亦可先保留');
    expect(dialog).not.toHaveTextContent('找不到檔案');
    expect(dialog).not.toHaveTextContent('未能移入');
    await fireEvent.click(screen.getByRole('button', { name: '清除舊檔案' }));
    await waitFor(() => expect(document.querySelector('dialog[open]')).toBeNull());
    expect(commands()).not.toContain('keep_legacy_attachment_originals');
    expect(toasts.at(-1)?.message).toBe('已清除 38 個舊檔案');
  });

  it('先保留時記下，不刪除', async () => {
    await start();
    finish(report({ originals: 1, askToDelete: true }));
    await fireEvent.click(await screen.findByRole('button', { name: '先保留' }));
    expect(commands()).toEqual(['import_legacy_attachments', 'keep_legacy_attachment_originals']);
    expect(document.querySelector('dialog[open]')).toBeNull();
  });

  it('有檔案沒有移入時，在詢問的同時說明', async () => {
    await start();
    finish(report({ originals: 3, askToDelete: true, missing: 1, failed: 1, reportUnmoved: true }));
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog).toHaveTextContent('1 個附件找不到檔案');
    expect(dialog).toHaveTextContent('已移入的檔案不再需要，建議一併清除。');
    expect(dialog).not.toHaveTextContent('舊資料夾內的檔案已不再需要');
    expect(dialog).toHaveTextContent('1 個附件未能移入，仍留在舊資料夾，清除時不會刪除');
    expect(screen.queryByText('部分附件未能移入')).not.toBeVisible();
  });

  it('只有沒移入的檔案時單獨說明一次', async () => {
    await start();
    finish(report({ missing: 2, reportUnmoved: true }));
    const dialog = await screen.findByRole('dialog', { name: '部分附件未能移入' });
    expect(dialog).toHaveTextContent('2 個附件找不到檔案');
    await fireEvent.click(screen.getByRole('button', { name: '關閉' }));
    expect(document.querySelector('dialog[open]')).toBeNull();
    expect(commands()).toEqual(['import_legacy_attachments']);
  });
});
