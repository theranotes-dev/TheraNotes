import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
const ask = vi.fn();
const unlisten = vi.fn();
let progressHandler: ((event: { payload: unknown }) => void) | null = null;

vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ ask: (...args: unknown[]) => ask(...args) }));
vi.mock('@tauri-apps/api/event', () => ({
  listen: async (_name: string, handler: (event: { payload: unknown }) => void) => {
    progressHandler = handler;
    return unlisten;
  }
}));

import { moveLegacyAttachments, resetLegacyAttachmentMoveForTests } from './legacyAttachments.ts';

function report(overrides: Record<string, unknown> = {}) {
  return { imported: 0, missing: 0, failed: 0, originals: 0, askToDelete: false, ...overrides };
}

beforeEach(() => {
  invoke.mockReset();
  ask.mockReset();
  unlisten.mockReset();
  progressHandler = null;
  resetLegacyAttachmentMoveForTests();
  vi.spyOn(console, 'error').mockImplementation(() => undefined);
});

function commands() {
  return invoke.mock.calls.map(([name]) => name);
}

describe('moveLegacyAttachments', () => {
  it('沒有需要詢問的原檔時只移入，不跳出詢問', async () => {
    invoke.mockResolvedValue(report());
    const onProgress = vi.fn();
    await moveLegacyAttachments(onProgress);
    expect(commands()).toEqual(['import_legacy_attachments']);
    expect(ask).not.toHaveBeenCalled();
    expect(onProgress).toHaveBeenLastCalledWith(null);
    expect(unlisten).toHaveBeenCalledTimes(1);
  });

  it('移入期間把進度交給畫面', async () => {
    const onProgress = vi.fn();
    invoke.mockImplementation(async () => {
      progressHandler?.({ payload: { done: 1, total: 2 } });
      progressHandler?.({ payload: { done: 2, total: 2 } });
      return report();
    });
    await moveLegacyAttachments(onProgress);
    expect(onProgress.mock.calls).toEqual([
      [{ done: 1, total: 2 }],
      [{ done: 2, total: 2 }],
      [null]
    ]);
  });

  it('同意刪除時刪除原檔', async () => {
    invoke.mockImplementation(async (name: string) =>
      name === 'import_legacy_attachments' ? report({ originals: 3, askToDelete: true }) : 3
    );
    ask.mockResolvedValue(true);
    await moveLegacyAttachments(vi.fn());
    expect(ask.mock.calls[0][0]).toContain('共 3 個');
    expect(commands()).toEqual(['import_legacy_attachments', 'delete_legacy_attachment_originals']);
  });

  it('選擇保留時記下，不刪除', async () => {
    invoke.mockImplementation(async (name: string) =>
      name === 'import_legacy_attachments' ? report({ originals: 1, askToDelete: true }) : null
    );
    ask.mockResolvedValue(false);
    await moveLegacyAttachments(vi.fn());
    expect(commands()).toEqual(['import_legacy_attachments', 'keep_legacy_attachment_originals']);
  });

  it('同一次執行只移入一次，失敗時下次再試', async () => {
    invoke.mockRejectedValueOnce('資料庫未連接或未解鎖');
    const onProgress = vi.fn();
    await moveLegacyAttachments(onProgress);
    expect(onProgress).toHaveBeenLastCalledWith(null);
    expect(unlisten).toHaveBeenCalledTimes(1);

    invoke.mockResolvedValue(report());
    await moveLegacyAttachments(vi.fn());
    await moveLegacyAttachments(vi.fn());
    expect(commands()).toEqual(['import_legacy_attachments', 'import_legacy_attachments']);
  });

  it('失敗時不把錯誤內容印到記錄', async () => {
    invoke.mockRejectedValueOnce(new Error('attachments/王小明/報告.pdf'));
    await moveLegacyAttachments(vi.fn());
    const printed = JSON.stringify((console.error as ReturnType<typeof vi.fn>).mock.calls);
    expect(printed).not.toContain('王小明');
  });
});
