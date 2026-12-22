import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
const unlisten = vi.fn();
let progressHandler: ((event: { payload: unknown }) => void) | null = null;

vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/api/event', () => ({
  listen: async (_name: string, handler: (event: { payload: unknown }) => void) => {
    progressHandler = handler;
    return unlisten;
  }
}));

import { isClosingHeld } from '#lib/shell/closeGuard.ts';
import { moveLegacyAttachments, resetLegacyAttachmentMoveForTests } from './legacyAttachments.ts';

function report(overrides: Record<string, unknown> = {}) {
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

beforeEach(() => {
  invoke.mockReset();
  unlisten.mockReset();
  progressHandler = null;
  resetLegacyAttachmentMoveForTests();
  vi.spyOn(console, 'error').mockImplementation(() => undefined);
});

function commands() {
  return invoke.mock.calls.map(([name]) => name);
}

describe('moveLegacyAttachments', () => {
  it('移入期間把進度交給畫面，結束後回傳結果', async () => {
    const onProgress = vi.fn();
    const result = report({ imported: 2, originals: 2, askToDelete: true });
    invoke.mockImplementation(async () => {
      // 移入途中不接受關閉視窗
      expect(isClosingHeld()).toBe(true);
      progressHandler?.({ payload: { done: 1, total: 2 } });
      progressHandler?.({ payload: { done: 2, total: 2 } });
      return result;
    });
    expect(await moveLegacyAttachments(onProgress)).toEqual(result);
    expect(onProgress.mock.calls).toEqual([
      [{ done: 1, total: 2 }],
      [{ done: 2, total: 2 }],
      [null]
    ]);
    expect(commands()).toEqual(['import_legacy_attachments']);
    expect(unlisten).toHaveBeenCalledTimes(1);
    expect(isClosingHeld()).toBe(false);
  });

  it('同一次執行只移入一次，失敗時下次再試', async () => {
    invoke.mockRejectedValueOnce('NOT_SIGNED_IN');
    const onProgress = vi.fn();
    expect(await moveLegacyAttachments(onProgress)).toBeNull();
    expect(onProgress).toHaveBeenLastCalledWith(null);
    expect(unlisten).toHaveBeenCalledTimes(1);

    invoke.mockResolvedValue(report());
    expect(await moveLegacyAttachments(vi.fn())).toEqual(report());
    expect(await moveLegacyAttachments(vi.fn())).toBeNull();
    expect(commands()).toEqual(['import_legacy_attachments', 'import_legacy_attachments']);
  });

  it('失敗時不把錯誤內容印到記錄', async () => {
    invoke.mockRejectedValueOnce(new Error('attachments/王小明/報告.pdf'));
    await moveLegacyAttachments(vi.fn());
    const printed = JSON.stringify((console.error as ReturnType<typeof vi.fn>).mock.calls);
    expect(printed).not.toContain('王小明');
  });
});
