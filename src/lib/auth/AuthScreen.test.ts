import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { get } from 'svelte/store';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/api/app', () => ({ getVersion: async () => '2.0.0' }));
const open = vi.fn();
vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: (...args: unknown[]) => open(...args),
  save: vi.fn()
}));

import { isAuthenticated } from '#lib/stores/authStore.ts';
import AuthScreen from './AuthScreen.svelte';

type Backend = {
  firstRun: boolean;
  exists: boolean;
  recoveryAvailable: boolean;
  hasCode: boolean;
  password: string;
  code: string;
  needsUpgrade: boolean;
};

let backend: Backend;
const NEW_CODE = 'NEWC-ODE2-3456-789A-BCDE-FGHJ';

beforeEach(() => {
  isAuthenticated.set(false);
  backend = {
    firstRun: false,
    exists: true,
    recoveryAvailable: true,
    hasCode: true,
    password: 'correct',
    code: 'K7QM-4XTR-9HWD-2BNF-6YJC-P3VA',
    needsUpgrade: false
  };
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    switch (command) {
      case 'is_first_run':
        return backend.firstRun;
      case 'database_location':
        return {
          path: '/data/TheraNotes.tndb',
          exists: backend.exists,
          recoveryAvailable: backend.recoveryAvailable
        };
      case 'unlock_database':
        if (!backend.exists && !args.createIfNotExists) throw 'DB_FILE_NOT_FOUND';
        if (backend.exists && args.password !== backend.password) throw 'WRONG_PASSWORD';
        if (backend.needsUpgrade && !args.confirmUpgrade) throw 'UPGRADE_CONFIRMATION_REQUIRED';
        return null;
      case 'has_recovery_code':
        return backend.hasCode;
      case 'issue_recovery_code':
        backend.hasCode = true;
        return NEW_CODE;
      case 'verify_recovery_code':
        if (args.code !== backend.code) throw 'RECOVERY_CODE_INCORRECT';
        return null;
      case 'reset_password_with_recovery_code':
        backend.password = args.newPassword as string;
        return NEW_CODE;
      case 'get_default_db_dirs':
        return ['/data'];
      default:
        return null;
    }
  });
});

async function typeInto(label: string, value: string) {
  await fireEvent.input(await screen.findByLabelText(label), { target: { value } });
}

describe('登入', () => {
  it('密碼正確就進入程式，不再顯示還原碼', async () => {
    render(AuthScreen);
    await typeInto('資料庫密碼', 'correct');
    await fireEvent.click(screen.getByRole('button', { name: '解鎖資料庫' }));

    await waitFor(() => expect(get(isAuthenticated)).toBe(true));
    expect(invoke).not.toHaveBeenCalledWith('issue_recovery_code', expect.anything());
  });

  it('密碼不正確時在欄位下方說明，仍留在登入頁', async () => {
    render(AuthScreen);
    await typeInto('資料庫密碼', 'nope');
    await fireEvent.click(screen.getByRole('button', { name: '解鎖資料庫' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('密碼不正確，請再輸入一次。');
    expect(get(isAuthenticated)).toBe(false);
  });

  it('無法登入後才提供由備份還原', async () => {
    render(AuthScreen);
    await typeInto('資料庫密碼', 'nope');
    expect(screen.queryByRole('button', { name: '由備份還原' })).not.toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '解鎖資料庫' }));

    await fireEvent.click(await screen.findByRole('button', { name: '由備份還原' }));
    expect(screen.getByRole('dialog', { name: '還原資料庫' })).toBeInTheDocument();
  });

  it('顯示資料庫位置；沒有還原資料的資料庫不顯示「忘記密碼」', async () => {
    backend.recoveryAvailable = false;
    render(AuthScreen);

    expect(await screen.findByText('/data/TheraNotes.tndb')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: '忘記密碼' })).not.toBeInTheDocument();
  });

  it('還沒有還原碼的資料庫，登入後先發放並要求保存，勾選後才能進入', async () => {
    backend.hasCode = false;
    render(AuthScreen);
    await typeInto('資料庫密碼', 'correct');
    await fireEvent.click(screen.getByRole('button', { name: '解鎖資料庫' }));

    // 還原碼在畫面上與列印用的區塊各出現一次
    expect(await screen.findAllByText(NEW_CODE)).toHaveLength(2);
    expect(screen.getByRole('heading', { name: '保存還原碼' })).toBeInTheDocument();
    expect(get(isAuthenticated)).toBe(false);

    const start = screen.getByRole('button', { name: '開始使用' });
    expect(start).toBeDisabled();
    await fireEvent.click(screen.getByLabelText('已將還原碼保存於安全的地方'));
    expect(start).toBeEnabled();
    await fireEvent.click(start);
    expect(get(isAuthenticated)).toBe(true);
  });

  it('需要升級的資料庫先詢問，確認後才升級並登入', async () => {
    backend.needsUpgrade = true;
    render(AuthScreen);
    await typeInto('資料庫密碼', 'correct');
    await fireEvent.click(screen.getByRole('button', { name: '解鎖資料庫' }));

    await fireEvent.click(await screen.findByText('升級並登入'));
    await waitFor(() => expect(get(isAuthenticated)).toBe(true));
    expect(invoke).toHaveBeenCalledWith(
      'unlock_database',
      expect.objectContaining({ confirmUpgrade: true })
    );
  });
});

describe('找不到資料庫', () => {
  it('檔案不在時說明原位置，重新嘗試找到後回到登入頁', async () => {
    backend.exists = false;
    render(AuthScreen);

    expect(await screen.findByRole('heading', { name: '找不到資料庫' })).toBeInTheDocument();
    expect(screen.getByText('/data/TheraNotes.tndb')).toBeInTheDocument();

    backend.exists = true;
    await fireEvent.click(screen.getByRole('button', { name: '重新嘗試' }));
    expect(await screen.findByLabelText('資料庫密碼')).toBeInTheDocument();
  });
});

describe('以還原碼重設密碼', () => {
  async function openRecovery() {
    render(AuthScreen);
    await fireEvent.click(await screen.findByRole('button', { name: '忘記密碼' }));
    expect(screen.getByText('步驟 1 / 2')).toBeInTheDocument();
  }

  it('還原碼不正確時留在步驟 1 並說明', async () => {
    await openRecovery();
    await typeInto('還原碼', 'AAAA-BBBB');
    await fireEvent.click(screen.getByRole('button', { name: '驗證還原碼' }));

    expect(await screen.findByRole('alert')).toHaveTextContent(
      '還原碼不正確，請對照保存的還原碼再輸入一次。'
    );
    expect(screen.getByText('步驟 1 / 2')).toBeInTheDocument();
  });

  it('驗證後設定新密碼，顯示新的還原碼，完成後以新密碼登入', async () => {
    await openRecovery();
    await typeInto('還原碼', backend.code);
    await fireEvent.click(screen.getByRole('button', { name: '驗證還原碼' }));

    expect(await screen.findByText('步驟 2 / 2')).toBeInTheDocument();

    // 兩次輸入不一致時不送出
    await typeInto('新密碼', 'brand-new');
    await typeInto('確認新密碼', 'brand-old');
    await fireEvent.click(screen.getByRole('button', { name: '重設密碼' }));
    expect(await screen.findByText('兩次輸入的密碼不一致。')).toBeInTheDocument();
    expect(invoke).not.toHaveBeenCalledWith('reset_password_with_recovery_code', expect.anything());

    await typeInto('確認新密碼', 'brand-new');
    await fireEvent.click(screen.getByRole('button', { name: '重設密碼' }));

    expect(await screen.findByRole('heading', { name: '保存新的還原碼' })).toBeInTheDocument();
    expect(screen.getAllByText(NEW_CODE)).toHaveLength(2);

    await fireEvent.click(screen.getByLabelText('已將還原碼保存於安全的地方'));
    await fireEvent.click(screen.getByRole('button', { name: '完成' }));
    await waitFor(() => expect(get(isAuthenticated)).toBe(true));
    expect(invoke).toHaveBeenCalledWith(
      'unlock_database',
      expect.objectContaining({ password: 'brand-new' })
    );
  });
});

describe('首次設定', () => {
  it('依序選擇全新開始、位置、密碼，建立後顯示還原碼', async () => {
    backend.firstRun = true;
    backend.exists = false;
    backend.hasCode = false;
    render(AuthScreen);

    expect(await screen.findByRole('heading', { name: '歡迎使用 TheraNotes' })).toBeInTheDocument();
    // 第一次開啟程式沒有登入頁可以返回
    expect(screen.queryByText('返回登入')).not.toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '繼續' }));

    expect(await screen.findByText('本機（建議）')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: '繼續' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('set_custom_db_dir', {
        newDir: '/data',
        moveExisting: false
      })
    );

    expect(await screen.findByRole('heading', { name: '設定資料庫密碼' })).toBeInTheDocument();
    await typeInto('密碼', 'abc');
    await typeInto('確認密碼', 'abc');
    await fireEvent.click(screen.getByRole('button', { name: '建立資料庫' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('密碼至少 4 個字元。');

    await typeInto('密碼', 'long-enough');
    await typeInto('確認密碼', 'long-enough');
    await fireEvent.click(screen.getByRole('button', { name: '建立資料庫' }));

    // 還原碼在畫面上與列印用的區塊各出現一次
    expect(await screen.findAllByText(NEW_CODE)).toHaveLength(2);
    expect(invoke).toHaveBeenCalledWith(
      'unlock_database',
      expect.objectContaining({ password: 'long-enough', createIfNotExists: true })
    );
  });

  it('所選資料夾已有資料庫時不建立新的，改到登入頁解鎖', async () => {
    backend.firstRun = true;
    render(AuthScreen);

    await fireEvent.click(await screen.findByRole('button', { name: '繼續' }));
    await screen.findByText('本機（建議）');
    await fireEvent.click(screen.getByRole('button', { name: '繼續' }));

    expect(await screen.findByLabelText('資料庫密碼')).toBeInTheDocument();
  });

  it('選擇現有資料庫時，檔案選擇器從建議的本機資料夾開始', async () => {
    backend.firstRun = true;
    open.mockReset();
    open.mockResolvedValue(null);
    render(AuthScreen);

    await fireEvent.click(await screen.findByLabelText(/使用現有資料庫/));
    await fireEvent.click(screen.getByRole('button', { name: '繼續' }));
    await fireEvent.click(await screen.findByRole('button', { name: '選擇資料庫位置' }));

    await waitFor(() =>
      expect(open).toHaveBeenCalledWith(
        expect.objectContaining({ directory: false, defaultPath: '/data' })
      )
    );
  });
});
