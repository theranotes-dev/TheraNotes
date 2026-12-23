import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import { dismissAllToasts, runToastAction, toasts } from '#lib/ui/toast.svelte.ts';
import FormFieldSettings from './FormFieldSettings.svelte';
import { allOff, allOn, withOnly, type Visibility } from './formFields.ts';

let stored: Visibility;
let failSave: boolean;

beforeEach(() => {
  dismissAllToasts();
  failSave = false;
  stored = withOnly(allOn({}), ['gender', 'birth_date', 'schedule', 'remarks']);
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: { settings?: Visibility } = {}) => {
    switch (command) {
      case 'get_field_visibility_settings':
        return { ...stored };
      case 'save_field_visibility_settings':
        if (failSave) throw 'No space left on device (os error 28)';
        stored = { ...args.settings };
        return null;
      case 'reset_field_visibility_to_defaults':
        stored = withOnly(stored, ['gender', 'department']);
        return { ...stored };
      default:
        return null;
    }
  });
});

const group = (name: string) => screen.getByRole('group', { name });
const box = (groupName: string, name: string) =>
  within(group(groupName)).getByRole('checkbox', { name });

async function open() {
  render(FormFieldSettings);
  await screen.findByRole('heading', { name: '表單欄位' });
}

describe('設定「表單欄位」', () => {
  it('照畫布 A18 列出說明、10 類與筆數', async () => {
    await open();
    expect(
      screen.getByText(
        '每位個案預設顯示的欄位，個別個案可於個案頁的「調整欄位」增減。取消勾選不會刪除已填寫的資料。'
      )
    ).toBeInTheDocument();
    for (const name of [
      '基本資訊',
      '聯絡方式',
      '個案管理',
      '晤談資訊',
      '緊急聯絡人',
      '專業背景',
      '家庭背景',
      '臨床資訊',
      '相關人員',
      '其他資訊'
    ]) {
      expect(group(name)).toBeInTheDocument();
    }
    expect(within(group('基本資訊')).getByText('4 / 6')).toBeInTheDocument();
    expect(box('基本資訊', '個案代號（必填）')).toBeDisabled();
    expect(box('基本資訊', '個案代號（必填）')).toBeChecked();
    expect(box('基本資訊', '身分證字號')).not.toBeChecked();
    expect(box('晤談資訊', '固定時段')).toBeChecked();
    expect(box('其他資訊', '附件')).not.toBeChecked();
  });

  it('勾選後立即存入，整組欄位一起改', async () => {
    await open();
    await fireEvent.click(box('晤談資訊', '固定時段'));
    await waitFor(() => expect(stored.show_recurr_start_time).toBe(false));
    expect(stored.show_recurr_day_of_week).toBe(false);
    expect(stored.show_gender).toBe(true);
    await fireEvent.click(box('其他資訊', '附件'));
    await waitFor(() => expect(stored.show_attachments).toBe(true));
    expect(within(group('其他資訊')).getByText('2 / 4')).toBeInTheDocument();
  });

  it('快速套用標出目前符合的一項，並可復原', async () => {
    await open();
    const before = { ...stored };
    const minimal = screen.getByRole('button', { name: '最精簡' });
    expect(minimal).toHaveAttribute('aria-pressed', 'false');
    await fireEvent.click(minimal);
    await waitFor(() => expect(minimal).toHaveAttribute('aria-pressed', 'true'));
    expect(stored).toEqual(
      withOnly(before, ['gender', 'phone', 'case_status', 'risk_level', 'schedule'])
    );
    await waitFor(() => expect(toasts[0]?.message).toBe('已套用「最精簡」'));

    await runToastAction(toasts[0]);
    await waitFor(() => expect(stored).toEqual(before));
    expect(minimal).toHaveAttribute('aria-pressed', 'false');
  });

  it('全選、取消全選與恢復預設', async () => {
    await open();
    await fireEvent.click(screen.getByRole('button', { name: '全選' }));
    await waitFor(() => expect(stored).toEqual(allOn({})));
    await fireEvent.click(screen.getByRole('button', { name: '取消全選' }));
    await waitFor(() => expect(stored).toEqual(allOff({})));
    await fireEvent.click(screen.getByRole('button', { name: '恢復預設' }));
    await waitFor(() => expect(box('基本資訊', '系級')).toBeChecked());
    await waitFor(() => expect(toasts.at(-1)?.message).toBe('已恢復預設'));
    await runToastAction(toasts.at(-1)!);
    await waitFor(() => expect(stored).toEqual(allOff({})));
  });

  it('存不了時說明原因，勾選回到原本的樣子', async () => {
    await open();
    failSave = true;
    const phone = box('聯絡方式', '電話');
    await fireEvent.click(phone);
    expect(await screen.findByText('磁碟空間不足，請清出空間後再試。')).toBeInTheDocument();
    expect(phone).not.toBeChecked();
    await fireEvent.click(screen.getByRole('button', { name: '全選' }));
    await waitFor(() => expect(box('聯絡方式', '電話')).not.toBeChecked());
    expect(toasts).toHaveLength(0);
  });

  it('沒有任何改變時不顯示操作訊息', async () => {
    await open();
    await fireEvent.click(screen.getByRole('button', { name: '全選' }));
    await waitFor(() => expect(toasts).toHaveLength(1));
    dismissAllToasts();
    await fireEvent.click(screen.getByRole('button', { name: '全選' }));
    expect(toasts).toHaveLength(0);
  });

  it('套用後又另外勾選，就收起復原，免得蓋掉後來的勾選', async () => {
    await open();
    await fireEvent.click(screen.getByRole('button', { name: '最精簡' }));
    await waitFor(() => expect(toasts).toHaveLength(1));
    await fireEvent.click(box('聯絡方式', '地址'));
    expect(toasts).toHaveLength(0);
    await waitFor(() => expect(stored.show_address).toBe(true));
  });

  it('連續勾選時，前一次存不了不影響後一次', async () => {
    await open();
    let first = true;
    const original = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command: string, args: never) => {
      if (command === 'save_field_visibility_settings' && first) {
        first = false;
        throw '磁碟忙碌';
      }
      return original(command, args);
    });
    const phone = box('聯絡方式', '電話');
    const email = box('聯絡方式', 'Email');
    await Promise.all([fireEvent.click(phone), fireEvent.click(email)]);
    await waitFor(() => expect(stored.show_email).toBe(true));
    // 畫面與存下的設定一致
    await waitFor(() => expect(phone).toBeChecked());
    expect(stored.show_phone).toBe(true);
    expect(email).toBeChecked();
  });

  it('讀不到設定時說明原因，不顯示欄位', async () => {
    invoke.mockRejectedValueOnce('無法讀取');
    render(FormFieldSettings);
    expect(await screen.findByText('無法讀取設定')).toBeInTheDocument();
    expect(screen.queryByRole('checkbox')).toBeNull();
  });
});
