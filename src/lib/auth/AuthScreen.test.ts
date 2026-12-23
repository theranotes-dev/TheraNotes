import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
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

import { isClosingHeld } from '#lib/shell/closeGuard.ts';
import { isAuthenticated } from '#lib/stores/authStore.ts';
import { authFlow } from './authFlow.svelte.ts';
import AuthScreen from './AuthScreen.svelte';

type Backend = {
  firstRun: boolean;
  exists: boolean;
  empty: boolean;
  fallback: { path: string; modified: string } | null;
  recoveryAvailable: boolean;
  hasCode: boolean;
  password: string;
  code: string;
  needsUpgrade: boolean;
  /** 解鎖時依序丟出的錯誤（密碼正確、已確認升級之後） */
  unlockFailures: { code: string; kept?: string | null; detail?: string | null }[];
};

let backend: Backend;
const unlockError = (code: string) => ({ code, kept: null, detail: null });
const NEW_CODE = 'NEWC-ODE2-3456-789A-BCDE-FGHJ';

beforeEach(() => {
  isAuthenticated.set(false);
  vi.spyOn(console, 'error').mockImplementation(() => undefined);
  backend = {
    firstRun: false,
    exists: true,
    empty: false,
    fallback: null,
    recoveryAvailable: true,
    hasCode: true,
    password: 'correct',
    code: 'K7QM-4XTR-9HWD-2BNF-6YJC-P3VA',
    needsUpgrade: false,
    unlockFailures: []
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
          empty: backend.empty,
          recoveryAvailable: backend.recoveryAvailable,
          fallback: backend.fallback
        };
      case 'unlock_database':
        if (!backend.exists && !args.createIfNotExists) throw unlockError('DB_FILE_NOT_FOUND');
        if (backend.empty && !args.createIfNotExists) throw unlockError('DATABASE_EMPTY');
        if (backend.exists && !backend.empty && args.password !== backend.password)
          throw unlockError('WRONG_PASSWORD');
        if (backend.needsUpgrade && !args.confirmUpgrade)
          throw unlockError('UPGRADE_CONFIRMATION_REQUIRED');
        if (backend.unlockFailures.length) {
          const failure = backend.unlockFailures.shift()!;
          throw { kept: null, detail: null, ...failure };
        }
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
      case 'get_backup_settings':
        return {
          enabled: false,
          backup_dir: null,
          default_folder: '/backups',
          frequency: 'weekly',
          keep_count: 10
        };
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

  it('登入前就能切換語言，已顯示的說明也跟著換', async () => {
    render(AuthScreen);
    await typeInto('資料庫密碼', 'nope');
    await fireEvent.click(screen.getByRole('button', { name: '解鎖資料庫' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('密碼不正確');

    await fireEvent.click(screen.getByRole('radio', { name: 'EN' }));
    expect(screen.getByRole('alert')).toHaveTextContent('password');
    expect(screen.getByRole('radiogroup', { name: 'Language' })).toBeInTheDocument();

    await fireEvent.click(screen.getByRole('radio', { name: '繁中' }));
    expect(screen.getByRole('alert')).toHaveTextContent('密碼不正確');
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
    // 這時不可換成另一個資料庫，還原碼只顯示這一次
    expect(authFlow.occupied).toBe(true);
    expect(authFlow.held).toBe(1);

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

  async function startUpgrade() {
    backend.needsUpgrade = true;
    render(AuthScreen);
    await typeInto('資料庫密碼', 'correct');
    await fireEvent.click(screen.getByRole('button', { name: '解鎖資料庫' }));
    await fireEvent.click(await screen.findByRole('button', { name: '升級並登入' }));
  }

  it('升級期間顯示進行中，不能關閉對話框也不能關閉視窗', async () => {
    let finish = () => {};
    const original = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
      if (command === 'unlock_database' && args.confirmUpgrade) {
        await new Promise<void>((resolve) => (finish = resolve));
      }
      return original(command, args);
    });
    await startUpgrade();

    const dialog = await screen.findByRole('dialog', { name: '正在升級資料庫' });
    expect(dialog).toHaveTextContent('完成前請勿關閉 TheraNotes');
    expect(within(dialog).queryByRole('button')).not.toBeInTheDocument();
    expect(isClosingHeld()).toBe(true);

    finish();
    await waitFor(() => expect(get(isAuthenticated)).toBe(true));
    expect(isClosingHeld()).toBe(false);
  });

  it('升級沒有完成時說明資料沒有變動與原本的資料庫位置，再試一次成功後登入', async () => {
    backend.unlockFailures = [
      { code: 'UPGRADE_FAILED', kept: '/data/TheraNotes.db', detail: 'DATABASE_VERSION_UNKNOWN' }
    ];
    await startUpgrade();

    const alert = await screen.findByRole('alert');
    expect(alert).toHaveTextContent('升級未完成');
    expect(alert).toHaveTextContent('資料維持原狀，內容沒有變動。');
    const dialog = screen.getByRole('dialog', { name: '升級資料庫' });
    expect(dialog).toHaveTextContent('原本的資料庫 /data/TheraNotes.db');
    expect(dialog).toHaveTextContent('仍可以舊版 TheraNotes 開啟');
    expect(dialog).toHaveTextContent('詳細資訊：無法辨識此資料庫的版本。');
    expect(get(isAuthenticated)).toBe(false);

    const again = screen.getByRole('button', { name: '再試一次' });
    expect(again).toHaveFocus();
    await fireEvent.click(again);
    await waitFor(() => expect(get(isAuthenticated)).toBe(true));
  });

  it('磁碟空間不足時說明要清出空間；升級前的備份不說成可用舊版開啟', async () => {
    backend.unlockFailures = [
      { code: 'UPGRADE_DISK_FULL', kept: '/data/TheraNotes.before-upgrade-v20.tndb' }
    ];
    await startUpgrade();

    expect(await screen.findByRole('alert')).toHaveTextContent('請清出空間後再試一次');
    const dialog = screen.getByRole('dialog', { name: '升級資料庫' });
    expect(dialog).toHaveTextContent('升級前的備份 /data/TheraNotes.before-upgrade-v20.tndb');
    expect(dialog).not.toHaveTextContent('仍可以舊版');

    // 取消後回到登入頁，可由備份還原
    await fireEvent.click(screen.getByRole('button', { name: '取消' }));
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: '由備份還原' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '解鎖資料庫' })).toBeEnabled();
  });

  it('較新版本建立的資料庫說明要更新程式', async () => {
    backend.unlockFailures = [{ code: 'DB_NEWER_THAN_APP' }];
    render(AuthScreen);
    await typeInto('資料庫密碼', 'correct');
    await fireEvent.click(screen.getByRole('button', { name: '解鎖資料庫' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('請將 TheraNotes 更新至最新版本');
  });

  it('其他原因換成說明，不顯示系統的英文', async () => {
    backend.unlockFailures = [{ code: 'UNLOCK_FAILED', detail: 'disk I/O error' }];
    render(AuthScreen);
    await typeInto('資料庫密碼', 'correct');
    await fireEvent.click(screen.getByRole('button', { name: '解鎖資料庫' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(
      '無法開啟資料庫：無法讀寫資料庫。請確認資料庫所在的磁碟已連接，且具有存取權限。'
    );
  });
});

describe('資料庫檔案沒有內容', () => {
  const EMPTY = /資料庫檔案沒有內容/;

  it('一開始就說明並提供由備份還原，內容回來後可以照常登入', async () => {
    backend.empty = true;
    backend.recoveryAvailable = false;
    render(AuthScreen);

    expect(await screen.findByRole('alert')).toHaveTextContent(EMPTY);
    expect(screen.getByRole('button', { name: '由備份還原' })).toBeInTheDocument();

    // 任何密碼都不能進入，也不會建立新的資料庫
    await typeInto('資料庫密碼', 'anything');
    await fireEvent.click(screen.getByRole('button', { name: '解鎖資料庫' }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith(
        'unlock_database',
        expect.objectContaining({ password: 'anything', createIfNotExists: false })
      )
    );
    expect(await screen.findByRole('alert')).toHaveTextContent(EMPTY);
    expect(get(isAuthenticated)).toBe(false);

    // 例如雲端資料夾同步完成
    backend.empty = false;
    await typeInto('資料庫密碼', 'correct');
    await fireEvent.click(screen.getByRole('button', { name: '解鎖資料庫' }));
    await waitFor(() => expect(get(isAuthenticated)).toBe(true));
  });

  it('開啟程式之後才變成沒有內容時，登入會擋下並說明', async () => {
    render(AuthScreen);
    await typeInto('資料庫密碼', 'correct');
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();

    backend.empty = true;
    await fireEvent.click(screen.getByRole('button', { name: '解鎖資料庫' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(EMPTY);
    expect(screen.getByRole('button', { name: '由備份還原' })).toBeInTheDocument();
    expect(get(isAuthenticated)).toBe(false);
  });

  it('選擇全新開始時，可以在同一個位置建立新的資料庫', async () => {
    backend.firstRun = true;
    backend.empty = true;
    render(AuthScreen);
    await fireEvent.click(await screen.findByRole('button', { name: '繼續' }));
    await screen.findByText('本機（建議）');
    await fireEvent.click(screen.getByRole('button', { name: '繼續' }));

    expect(await screen.findByRole('heading', { name: '設定資料庫密碼' })).toBeInTheDocument();
  });
});

describe('找不到資料庫', () => {
  it('檔案不在時說明原位置，重新嘗試找到後回到登入頁', async () => {
    backend.exists = false;
    render(AuthScreen);

    expect(await screen.findByRole('heading', { name: '找不到資料庫' })).toBeInTheDocument();
    expect(screen.getByText('/data/TheraNotes.tndb')).toBeInTheDocument();
    expect(authFlow).toMatchObject({ occupied: false, missing: true });

    backend.exists = true;
    await fireEvent.click(screen.getByRole('button', { name: '重新嘗試' }));
    expect(await screen.findByLabelText('資料庫密碼')).toBeInTheDocument();
    expect(authFlow).toMatchObject({ occupied: false, missing: false });
  });

  it('重新選擇位置時預選「使用現有資料庫」，不會順手建立一個空的', async () => {
    backend.exists = false;
    render(AuthScreen);
    await fireEvent.click(await screen.findByRole('button', { name: '選擇資料庫位置' }));
    expect(await screen.findByLabelText(/使用現有資料庫/)).toBeChecked();
    expect(screen.getByLabelText(/全新開始/)).not.toBeChecked();
  });
});

describe('找不到資料庫，但預設的資料夾裡另有一個', () => {
  it('說明位置與最後修改時間，確認後改用', async () => {
    backend.exists = false;
    backend.fallback = { path: '/預設/TheraNotes.tndb', modified: '2026-12-21T18:40:00' };
    render(AuthScreen);
    expect(await screen.findByText('預設的資料夾中另有一個資料庫')).toBeInTheDocument();
    expect(screen.getByText('/預設/TheraNotes.tndb')).toBeInTheDocument();
    expect(screen.getByText('最後修改：2026-12-21 18:40')).toBeInTheDocument();
    backend.exists = true;
    await fireEvent.click(screen.getByRole('button', { name: '改用此資料庫' }));
    expect(await screen.findByLabelText('資料庫密碼')).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith('set_existing_db_path', {
      dbFilePath: '/預設/TheraNotes.tndb'
    });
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
  it('依序選擇全新開始、位置、密碼，建立後顯示還原碼，最後詢問自動備份', async () => {
    backend.firstRun = true;
    backend.exists = false;
    backend.hasCode = false;
    render(AuthScreen);

    expect(await screen.findByRole('heading', { name: '歡迎使用 TheraNotes' })).toBeInTheDocument();
    // 第一次開啟程式沒有登入頁可以返回
    expect(screen.queryByText('返回登入')).not.toBeInTheDocument();
    expect(screen.getByLabelText(/全新開始/)).toBeChecked();
    await fireEvent.click(screen.getByRole('button', { name: '繼續' }));

    expect(await screen.findByText('本機（建議）')).toBeInTheDocument();
    // 焦點跟著換到新的畫面，不留在已消失的按鈕
    expect(document.activeElement?.tagName).toBe('H1');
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
    expect(screen.getByLabelText('密碼')).toHaveFocus();

    await typeInto('密碼', 'long-enough');
    await typeInto('確認密碼', 'long-enough');
    await fireEvent.click(screen.getByRole('button', { name: '建立資料庫' }));

    // 還原碼在畫面上與列印用的區塊各出現一次
    expect(await screen.findAllByText(NEW_CODE)).toHaveLength(2);
    expect(invoke).toHaveBeenCalledWith(
      'unlock_database',
      expect.objectContaining({ password: 'long-enough', createIfNotExists: true })
    );

    await fireEvent.click(screen.getByLabelText('已將還原碼保存於安全的地方'));
    await fireEvent.click(screen.getByRole('button', { name: '繼續' }));
    expect(await screen.findByRole('heading', { name: '自動備份' })).toHaveFocus();
    expect(screen.getByLabelText('啟用自動備份')).toBeChecked();
    expect(screen.getByText('/backups')).toBeInTheDocument();
    expect(get(isAuthenticated)).toBe(false);
    await fireEvent.click(screen.getByRole('button', { name: '開始使用' }));
    await waitFor(() => expect(get(isAuthenticated)).toBe(true));
    expect(invoke).toHaveBeenCalledWith('save_backup_settings', {
      settings: { enabled: true, backup_dir: null, frequency: 'weekly', keep_count: 10 }
    });
  });

  async function setUpToBackup() {
    backend.firstRun = true;
    backend.exists = false;
    backend.hasCode = false;
    render(AuthScreen);
    await fireEvent.click(await screen.findByRole('button', { name: '繼續' }));
    await screen.findByText('本機（建議）');
    await fireEvent.click(screen.getByRole('button', { name: '繼續' }));
    await typeInto('密碼', 'long-enough');
    await typeInto('確認密碼', 'long-enough');
    await fireEvent.click(screen.getByRole('button', { name: '建立資料庫' }));
    await fireEvent.click(await screen.findByLabelText('已將還原碼保存於安全的地方'));
    await fireEvent.click(screen.getByRole('button', { name: '繼續' }));
  }

  it('自動備份可以改選資料夾', async () => {
    await setUpToBackup();
    open.mockReset().mockResolvedValue('/usb/備份');
    await fireEvent.click(await screen.findByRole('button', { name: /瀏覽/ }));
    expect(await screen.findByText('/usb/備份')).toBeInTheDocument();

    // 關閉時不顯示資料夾，再開啟時仍是選過的
    await fireEvent.click(screen.getByLabelText('啟用自動備份'));
    expect(screen.getByText('/usb/備份')).not.toBeVisible();
    expect(screen.getByText(/之後可於.*啟用/)).toBeInTheDocument();
    await fireEvent.click(screen.getByLabelText('啟用自動備份'));
    await fireEvent.click(screen.getByRole('button', { name: '開始使用' }));
    await waitFor(() => expect(get(isAuthenticated)).toBe(true));
    expect(invoke).toHaveBeenCalledWith('save_backup_settings', {
      settings: { enabled: true, backup_dir: '/usb/備份', frequency: 'weekly', keep_count: 10 }
    });
  });

  it('自動備份選過資料夾後可以改回預設位置', async () => {
    await setUpToBackup();
    open.mockReset().mockResolvedValue('/usb/備份');
    expect(await screen.findByText('/backups')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: '改用預設位置' })).not.toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: /瀏覽/ }));
    await fireEvent.click(await screen.findByRole('button', { name: '改用預設位置' }));
    expect(screen.getByText('/backups')).toBeInTheDocument();
  });

  it('關閉自動備份後進入程式', async () => {
    await setUpToBackup();
    await fireEvent.click(await screen.findByLabelText('啟用自動備份'));
    await fireEvent.click(screen.getByRole('button', { name: '開始使用' }));
    await waitFor(() => expect(get(isAuthenticated)).toBe(true));
    expect(invoke).toHaveBeenCalledWith('save_backup_settings', {
      settings: { enabled: false, backup_dir: null, frequency: 'weekly', keep_count: 10 }
    });
  });

  it.each(['get_backup_settings', 'save_backup_settings'])(
    '自動備份的設定讀不到或存不了（%s）時仍進入程式',
    async (failing) => {
      const respond = invoke.getMockImplementation()!;
      invoke.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
        if (command === failing) throw 'disk';
        return respond(command, args);
      });
      await setUpToBackup();
      if (failing === 'save_backup_settings')
        await fireEvent.click(await screen.findByRole('button', { name: '開始使用' }));
      await waitFor(() => expect(get(isAuthenticated)).toBe(true));
    }
  );

  it('資料夾不能用時說明原因，切換語言時跟著換', async () => {
    backend.firstRun = true;
    backend.exists = false;
    const respond = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
      if (command === 'set_custom_db_dir') throw 'FOLDER_UNUSABLE';
      return respond(command, args);
    });
    render(AuthScreen);
    await fireEvent.click(await screen.findByRole('button', { name: '繼續' }));
    await screen.findByText('本機（建議）');
    await fireEvent.click(screen.getByRole('button', { name: '繼續' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('無法使用此資料夾');

    await fireEvent.click(screen.getByRole('radio', { name: 'EN' }));
    expect(screen.getByRole('alert')).toHaveTextContent('This folder cannot be used');
    await fireEvent.click(screen.getByRole('radio', { name: '繁中' }));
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
