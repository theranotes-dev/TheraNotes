import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import UpgradeConfirmDialog from './UpgradeConfirmDialog.svelte';

describe('UpgradeConfirmDialog', () => {
  it('說明升級後無法再以舊版開啟，並可選擇升級或取消', async () => {
    const onConfirm = vi.fn();
    const onCancel = vi.fn();
    render(UpgradeConfirmDialog, { onConfirm, onCancel });

    expect(screen.getByText('升級後的資料庫無法再以舊版 TheraNotes 開啟。')).toBeInTheDocument();

    await fireEvent.click(screen.getByText('升級並登入'));
    expect(onConfirm).toHaveBeenCalledTimes(1);

    await fireEvent.click(screen.getByText('取消'));
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it('升級進行中時兩個按鈕都不能按', () => {
    render(UpgradeConfirmDialog, { isUpgrading: true, onConfirm: vi.fn(), onCancel: vi.fn() });

    expect(screen.getByText('升級中…')).toBeDisabled();
    expect(screen.getByText('取消')).toBeDisabled();
  });
});
