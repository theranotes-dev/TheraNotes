import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { get } from 'svelte/store';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const openUrl = vi.fn();
vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl: (url: string) => openUrl(url) }));

const windows = vi.hoisted(() => ({
  existing: null as null | { setFocus: () => Promise<void>; unminimize: () => Promise<void> },
  outcome: 'tauri://created',
  opened: [] as { label: string; options: { url: string; title: string } }[]
}));
vi.mock('@tauri-apps/api/webviewWindow', () => ({
  WebviewWindow: class {
    static getByLabel = async () => windows.existing;
    constructor(label: string, options: { url: string; title: string }) {
      windows.opened.push({ label, options });
    }
    async once(name: string, handler: (event: { payload: string }) => void) {
      if (name === windows.outcome) handler({ payload: 'not allowed' });
      return () => {};
    }
  }
}));

import { version } from '../../../package.json';
import { tourStore } from '#lib/stores/tourStore.ts';
import AboutPage from './AboutPage.svelte';

beforeEach(() => {
  openUrl.mockReset().mockResolvedValue(undefined);
  windows.existing = null;
  windows.outcome = 'tauri://created';
  windows.opened = [];
});

describe('關於頁（畫布 A39）', () => {
  it('顯示目前的版本與授權', () => {
    render(AboutPage);
    expect(screen.getByRole('heading', { level: 1, name: 'TheraNotes' })).toBeInTheDocument();
    expect(
      screen.getByText(new RegExp(`版本 ${version}\\s·\\sGPL-3.0-or-later`))
    ).toBeInTheDocument();
  });

  it('開發初衷先顯示摘要，閱讀全文後換成完整的原文', async () => {
    render(AboutPage);
    const story = screen.getByRole('region', { name: '開發 TheraNotes 的初衷' });
    expect(within(story).getByText(/嗨，我是開發 TheraNotes 的製作者 Ori_Lee/)).toBeInTheDocument();
    expect(within(story).getByText(/希望為你提供一個可靠的平台/)).toBeInTheDocument();
    expect(within(story).queryByText(/碩三實習/)).not.toBeInTheDocument();

    const more = within(story).getByRole('button', { name: '閱讀全文' });
    expect(more).toHaveAttribute('aria-expanded', 'false');
    await fireEvent.click(more);
    expect(within(story).getByText(/碩三實習/)).toBeInTheDocument();
    expect(within(story).getByText(/請隨喜 :D$/)).toBeInTheDocument();
    expect(within(story).getByText('2025.10.6')).toBeInTheDocument();
    expect(within(story).queryByText(/希望為你提供一個可靠的平台/)).not.toBeInTheDocument();
    await fireEvent.click(within(story).getByRole('button', { name: '收合' }));
    expect(within(story).queryByText(/碩三實習/)).not.toBeInTheDocument();
  });

  it('連結交給系統的瀏覽器開啟', async () => {
    render(AboutPage);
    for (const [name, url] of [
      [/官方網站/, 'https://theranotes.net'],
      [/原始碼/, 'https://github.com/theranotes-dev/TheraNotes'],
      [/意見回饋與問題回報/, 'https://github.com/theranotes-dev/TheraNotes/discussions'],
      ['贊助支持', 'https://portaly.cc/TheraNotes/support']
    ] as const) {
      await fireEvent.click(screen.getByRole('button', { name }));
      expect(openUrl).toHaveBeenLastCalledWith(url);
    }
  });

  it('連結開不了時說明網址，留在畫面上直到關閉', async () => {
    openUrl.mockRejectedValue('no browser');
    render(AboutPage);
    await fireEvent.click(screen.getByRole('button', { name: '贊助支持' }));
    const alert = await screen.findByRole('alert');
    expect(alert).toHaveTextContent('無法開啟連結');
    expect(alert).toHaveTextContent('https://portaly.cc/TheraNotes/support');
    await fireEvent.click(within(alert).getByRole('button', { name: '關閉' }));
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('貢獻者宇宙開在獨立的視窗，已經開著就切過去；開不了時說明', async () => {
    render(AboutPage);
    const button = screen.getByRole('button', { name: '貢獻者宇宙' });
    await fireEvent.click(button);
    await waitFor(() => expect(windows.opened).toHaveLength(1));
    expect(windows.opened[0]).toMatchObject({
      label: 'contributors',
      options: {
        url: 'https://theranotes.net/Contributor/Contributor',
        title: 'TheraNotes 貢獻者宇宙'
      }
    });

    const setFocus = vi.fn().mockResolvedValue(undefined);
    const unminimize = vi.fn().mockResolvedValue(undefined);
    windows.existing = { setFocus, unminimize };
    await fireEvent.click(button);
    await waitFor(() => expect(setFocus).toHaveBeenCalledOnce());
    expect(unminimize).toHaveBeenCalledOnce();
    expect(windows.opened).toHaveLength(1);

    windows.existing = null;
    windows.outcome = 'tauri://error';
    await fireEvent.click(button);
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'https://theranotes.net/Contributor/Contributor'
    );
  });

  it('可以重新觀看導覽，也看得到第三方授權聲明', async () => {
    render(AboutPage);
    await fireEvent.click(screen.getByRole('button', { name: '重新觀看' }));
    expect(get(tourStore).isOpen).toBe(true);
    tourStore.skipTour();
    await fireEvent.click(screen.getByRole('button', { name: /第三方授權聲明/ }));
    const dialog = screen.getByRole('dialog');
    expect(within(dialog).getByText(/SQLCipher License/)).toBeInTheDocument();
  });
});
