import { fireEvent, render, screen } from '@testing-library/svelte';
import { flushSync } from 'svelte';
import { describe, expect, it, vi } from 'vitest';
import { setLocale } from '#lib/i18n/index.svelte.ts';
import UpgradeDialog from './UpgradeDialog.svelte';

describe('UpgradeDialog', () => {
  it('說明升級後無法再以舊版開啟，並可選擇升級或取消', async () => {
    const onconfirm = vi.fn();
    const oncancel = vi.fn();
    render(UpgradeDialog, { onconfirm, oncancel });

    expect(screen.getByText('升級後的資料庫無法再以舊版 TheraNotes 開啟。')).toBeInTheDocument();

    await fireEvent.click(screen.getByRole('button', { name: '升級並登入' }));
    expect(onconfirm).toHaveBeenCalledTimes(1);

    await fireEvent.click(screen.getByRole('button', { name: '取消' }));
    expect(oncancel).toHaveBeenCalledTimes(1);
  });

  it('切換語言後，已顯示的視窗文字立即更新', () => {
    render(UpgradeDialog, { onconfirm: vi.fn(), oncancel: vi.fn() });
    try {
      setLocale('en');
      flushSync();
      expect(screen.getByText('Upgrade and sign in')).toBeInTheDocument();
      expect(screen.getByText('Cancel')).toBeInTheDocument();
    } finally {
      setLocale('zh-TW');
    }
  });
});
