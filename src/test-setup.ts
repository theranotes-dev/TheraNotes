// 讓測試可以使用 toBeInTheDocument() 這類針對畫面的斷言
import '@testing-library/jest-dom/vitest';

// jsdom 沒有版面，也沒有 ResizeObserver；元件用 bind:clientWidth 時需要它存在
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};
