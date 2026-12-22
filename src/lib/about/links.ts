// 關於頁與贊助提示用到的外部連結。
// 一律交給系統的瀏覽器或獨立的視窗開啟，不在主視窗裡換頁：主視窗離開程式的畫面後就回不來了。
import { openUrl } from '@tauri-apps/plugin-opener';
import { WebviewWindow } from '@tauri-apps/api/webviewWindow';

export const LINKS = {
  website: 'https://theranotes.net',
  source: 'https://github.com/theranotes-dev/TheraNotes',
  feedback: 'https://github.com/theranotes-dev/TheraNotes/discussions',
  sponsor: 'https://portaly.cc/TheraNotes/support',
  contributors: 'https://theranotes.net/Contributor/Contributor'
} as const;

export type LinkName = keyof typeof LINKS;

/** 以系統的瀏覽器開啟；貢獻者宇宙用獨立的視窗。開不了時丟出錯誤，由畫面說明網址。 */
export async function openLink(name: LinkName, windowTitle = 'TheraNotes'): Promise<void> {
  if (name === 'contributors') await openContributors(windowTitle);
  else await openUrl(LINKS[name]);
}

async function openContributors(title: string) {
  // 已經開著就切過去，不重複開
  const existing = await WebviewWindow.getByLabel('contributors');
  if (existing) {
    await existing.setFocus();
    return;
  }
  const view = new WebviewWindow('contributors', {
    url: LINKS.contributors,
    title,
    width: 1000,
    height: 700,
    center: true
  });
  // 視窗是否開成功要等事件，不會由建構子丟出錯誤
  await new Promise<void>((resolve, reject) => {
    void view.once('tauri://created', () => resolve());
    void view.once('tauri://error', (event) => reject(new Error(String(event.payload))));
  });
}
