// 讓測試可以使用 toBeInTheDocument() 這類針對畫面的斷言
import '@testing-library/jest-dom/vitest';

// jsdom 沒有版面，也沒有 ResizeObserver；元件用 bind:clientWidth 時需要它存在
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

// jsdom 的視窗預設寬 1024；側欄在這個寬度會收合成圖示，測試一律用寬畫面，要測窄視窗的自己改
window.innerWidth = 1400;
