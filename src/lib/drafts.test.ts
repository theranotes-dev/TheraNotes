import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import { createDraft, flushDrafts, moveLegacyDrafts, resetLegacyMoveForTests } from './drafts.ts';

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue(null);
  localStorage.clear();
  resetLegacyMoveForTests();
  vi.spyOn(console, 'error').mockImplementation(() => undefined);
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function calls(command: string) {
  return invoke.mock.calls.filter(([name]) => name === command);
}

describe('moveLegacyDrafts', () => {
  it('把舊草稿交給後端，成功後清除，其他設定不動', async () => {
    localStorage.setItem('newCaseForm_autosave', '{"name":"甲"}');
    localStorage.setItem('editCaseForm_autosave_12', '{"name":"乙"}');
    localStorage.setItem('sessionForm_autosave', '{"notes":"丙"}');
    localStorage.setItem('sessionForm_autosave_7', '{"notes":"丁"}');
    localStorage.setItem('app-zoom-level', '1.2');
    localStorage.setItem('sessionForm_autosave_x', '不是草稿鍵名');

    await moveLegacyDrafts();

    const [[, payload]] = calls('import_legacy_drafts');
    expect(new Map(payload.entries)).toEqual(
      new Map([
        ['newCaseForm_autosave', '{"name":"甲"}'],
        ['editCaseForm_autosave_12', '{"name":"乙"}'],
        ['sessionForm_autosave', '{"notes":"丙"}'],
        ['sessionForm_autosave_7', '{"notes":"丁"}']
      ])
    );
    expect(Object.keys(localStorage).sort()).toEqual(['app-zoom-level', 'sessionForm_autosave_x']);
  });

  it('沒有舊草稿時不呼叫後端', async () => {
    localStorage.setItem('app-zoom-level', '1.2');
    await moveLegacyDrafts();
    expect(invoke).not.toHaveBeenCalled();
  });

  it('後端失敗時保留舊草稿，下次再試', async () => {
    localStorage.setItem('newCaseForm_autosave', '{"name":"甲"}');
    invoke.mockRejectedValueOnce('NOT_SIGNED_IN');

    await moveLegacyDrafts();
    expect(localStorage.getItem('newCaseForm_autosave')).toBe('{"name":"甲"}');

    await moveLegacyDrafts();
    expect(calls('import_legacy_drafts')).toHaveLength(2);
    expect(localStorage.getItem('newCaseForm_autosave')).toBeNull();
  });

  it('成功後同一次執行不再重做', async () => {
    localStorage.setItem('newCaseForm_autosave', '{"name":"甲"}');
    await moveLegacyDrafts();
    await moveLegacyDrafts();
    expect(calls('import_legacy_drafts')).toHaveLength(1);
  });

  it('失敗時不把草稿內容印到記錄', async () => {
    localStorage.setItem('newCaseForm_autosave', '{"name":"不可外流"}');
    invoke.mockRejectedValueOnce(new Error('{"name":"不可外流"}'));
    await moveLegacyDrafts();
    const printed = JSON.stringify((console.error as ReturnType<typeof vi.fn>).mock.calls);
    expect(printed).not.toContain('不可外流');
  });
});

describe('createDraft', () => {
  it('讀取前先移入舊草稿，並帶上正確的對象', async () => {
    localStorage.setItem('editCaseForm_autosave_3', '{"name":"舊"}');
    invoke.mockImplementation(async (command: string) =>
      command === 'load_draft' ? '{"name":"舊"}' : null
    );

    const draft = createDraft({ kind: 'edit_case', caseId: 3 });
    expect(await draft.load()).toBe('{"name":"舊"}');

    expect(invoke.mock.calls.map(([name]) => name)).toEqual(['import_legacy_drafts', 'load_draft']);
    expect(calls('load_draft')[0][1]).toEqual({ kind: 'edit_case', caseId: 3, sessionId: null });
  });

  it('連續輸入只在停下來後寫入一次，內容是最後一版', async () => {
    vi.useFakeTimers();
    const draft = createDraft({ kind: 'new_session', caseId: 5 }, undefined, 400);

    draft.save('{"notes":"一"}');
    await vi.advanceTimersByTimeAsync(300);
    draft.save('{"notes":"一二"}');
    await vi.advanceTimersByTimeAsync(300);
    expect(calls('save_draft')).toHaveLength(0);

    await vi.advanceTimersByTimeAsync(100);
    expect(calls('save_draft')).toEqual([
      [
        'save_draft',
        { kind: 'new_session', caseId: 5, sessionId: null, content: '{"notes":"一二"}' }
      ]
    ]);
  });

  it('flush 立刻寫入還沒寫的內容，沒有內容時不呼叫後端', async () => {
    vi.useFakeTimers();
    const draft = createDraft({ kind: 'new_case' });

    await draft.flush();
    expect(invoke).not.toHaveBeenCalled();

    draft.save('{"name":"甲"}');
    await draft.flush();
    expect(calls('save_draft')).toHaveLength(1);

    // 已經寫過，計時器到了也不會再寫一次
    await vi.advanceTimersByTimeAsync(1000);
    expect(calls('save_draft')).toHaveLength(1);
  });

  it('discard 取消還沒寫入的內容，之後不會又把草稿寫回去', async () => {
    vi.useFakeTimers();
    const draft = createDraft({ kind: 'edit_session', caseId: 2, sessionId: 9 });

    draft.save('{"notes":"已送出的內容"}');
    await draft.discard();
    await vi.advanceTimersByTimeAsync(1000);
    await draft.flush();

    expect(calls('save_draft')).toHaveLength(0);
    expect(calls('discard_draft')).toEqual([
      ['discard_draft', { kind: 'edit_session', caseId: 2, sessionId: 9 }]
    ]);
  });

  it('寫入與刪除依呼叫順序送出，即使前一個還沒完成', async () => {
    const order: string[] = [];
    let finishSave: () => void = () => undefined;
    invoke.mockImplementation((command: string) => {
      if (command === 'save_draft') {
        return new Promise<void>((resolve) => {
          finishSave = () => {
            order.push('save 完成');
            resolve();
          };
        });
      }
      order.push(command);
      return Promise.resolve(null);
    });

    const draft = createDraft({ kind: 'new_case' });
    draft.save('{"name":"甲"}');
    expect(order.splice(0)).toEqual(['keep_draft']);
    const saving = draft.flush();
    const discarding = draft.discard();
    await Promise.resolve();
    expect(order).toEqual([]);

    finishSave();
    await Promise.all([saving, discarding]);
    expect(order).toEqual(['save 完成', 'discard_draft']);
  });

  it('寫入失敗時回報，內容留著，下次再試；捨棄後不再重試', async () => {
    const onresult = vi.fn();
    const draft = createDraft({ kind: 'new_case' }, onresult);
    draft.save('{"name":"甲"}');
    invoke.mockRejectedValueOnce('database is locked');
    expect(await draft.flush()).toBe(false);
    expect(onresult).toHaveBeenLastCalledWith(false);

    invoke.mockResolvedValue(null);
    expect(await draft.flush()).toBe(true);
    expect(onresult).toHaveBeenLastCalledWith(true);
    expect(calls('save_draft').at(-1)?.[1]).toMatchObject({ content: '{"name":"甲"}' });

    draft.save('{"name":"乙"}');
    invoke.mockRejectedValueOnce('database is locked');
    const saving = draft.flush();
    await draft.discard();
    await saving;
    const before = calls('save_draft').length;
    expect(await draft.flush()).toBe(true);
    expect(calls('save_draft')).toHaveLength(before);
  });

  it('每次輸入都先交給後端留著，程式直接結束時才補得回來；不影響真正寫入的時機', async () => {
    vi.useFakeTimers();
    invoke.mockImplementation((command: string) =>
      command === 'keep_draft' ? Promise.reject(new Error('失敗')) : Promise.resolve(null)
    );
    const draft = createDraft({ kind: 'new_session', caseId: 5 });
    draft.save('{"notes":"一"}');
    draft.save('{"notes":"一二"}');
    expect(calls('keep_draft').map(([, payload]) => payload)).toEqual([
      { kind: 'new_session', caseId: 5, sessionId: null, content: '{"notes":"一"}' },
      { kind: 'new_session', caseId: 5, sessionId: null, content: '{"notes":"一二"}' }
    ]);
    expect(calls('save_draft')).toHaveLength(0);
    expect(await draft.flush()).toBe(true);
    expect(calls('save_draft')).toHaveLength(1);
  });

  it('捨棄還沒完成時又輸入的內容，捨棄後再交給後端一次', async () => {
    vi.useFakeTimers();
    const draft = createDraft({ kind: 'new_session', caseId: 5 });
    draft.save('{"notes":"舊"}');
    const discarding = draft.discard();
    draft.save('{"notes":"新"}');
    await discarding;
    const order = invoke.mock.calls.map(([command, payload]) => [
      command,
      (payload as { content?: string }).content
    ]);
    expect(order.at(-1)).toEqual(['keep_draft', '{"notes":"新"}']);
    expect(order.at(-2)?.[0]).toBe('discard_draft');
    await draft.finish();
  });

  it('寫入到一半時離開，等它寫完並回報結果', async () => {
    let fail: () => void = () => undefined;
    invoke.mockImplementation(
      () => new Promise<void>((_resolve, reject) => (fail = () => reject('database is locked')))
    );
    const draft = createDraft({ kind: 'new_case' });
    draft.save('{"name":"甲"}');
    void draft.flush();
    const leaving = draft.finish();
    await Promise.resolve();
    fail();
    expect(await leaving).toBe(false);

    // 離開後不再重試，免得之後蓋掉新的草稿
    invoke.mockClear();
    expect(await flushDrafts()).toBe(true);
    expect(invoke).not.toHaveBeenCalled();
  });

  it('寫入失敗不會丟出例外，也不把內容印到記錄', async () => {
    invoke.mockRejectedValue(new Error('{"notes":"不可外流"}'));
    const draft = createDraft({ kind: 'new_case' });
    draft.save('{"notes":"不可外流"}');
    await expect(draft.flush()).resolves.toBe(false);
    await expect(draft.discard()).resolves.toBeUndefined();
    const printed = JSON.stringify((console.error as ReturnType<typeof vi.fn>).mock.calls);
    expect(printed).not.toContain('不可外流');
  });
});
