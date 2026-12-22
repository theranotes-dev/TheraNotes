import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import OnboardingTour from './OnboardingTour.svelte';

const steps = [
  { title: '第一步', description: '', selector: 'body', placement: 'center' as const },
  { title: '第二步', description: '', selector: 'body', placement: 'center' as const }
];

afterEach(() => document.querySelectorAll('dialog').forEach((dialog) => dialog.remove()));

describe('OnboardingTour', () => {
  it('上面有對話框時不攔截按鍵', async () => {
    render(OnboardingTour, { steps, isOpen: true, onComplete: vi.fn(), onSkip: vi.fn() });
    const dialog = document.createElement('dialog');
    dialog.setAttribute('open', '');
    document.body.append(dialog);

    // fireEvent 回傳 false 表示預設動作被取消，按鈕就不會被按下
    expect(await fireEvent.keyDown(window, { key: 'Enter' })).toBe(true);
    expect(screen.getByText('第一步')).toBeInTheDocument();

    dialog.remove();
    expect(await fireEvent.keyDown(window, { key: 'Enter' })).toBe(false);
    expect(screen.getByText('第二步')).toBeInTheDocument();
  });
});
