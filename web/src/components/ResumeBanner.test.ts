import { cleanup, fireEvent, render } from '@testing-library/svelte';
import { get } from 'svelte/store';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { setLocale } from '../lib/i18n';
import { makeDetail } from '../lib/resume.fixture';
import { toastMsg } from '../lib/toast';
import ResumeBanner from './ResumeBanner.svelte';

beforeEach(() => setLocale('en'));
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe('ResumeBanner', () => {
  it('shows position and what to re-check', () => {
    const { container } = render(ResumeBanner, { detail: makeDetail() });
    const text = container.textContent ?? '';
    expect(text).toContain('Group 3/5 · TASK-015 · 14/32 tasks');
    expect(text).toContain('2 tasks only claimed');
    expect(text).toContain('spec changed');
    expect(container.querySelector('a.fix')).toBeNull();
    cleanup();
    const fixed = render(ResumeBanner, { detail: makeDetail({ open_fixes: ['PLAN-shop-021'] }) });
    const link = fixed.container.querySelector('a.fix')!;
    expect(link.textContent).toContain('PLAN-shop-021');
    expect(link.getAttribute('href')).toBe('#/plan/PLAN-shop-021/flow');
  });

  it('copies the prompt to the clipboard', async () => {
    const writeText = vi.fn(async () => {});
    vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText } });
    const { getByRole } = render(ResumeBanner, { detail: makeDetail() });
    await fireEvent.click(getByRole('button', { name: /copy prompt/i }));
    expect(writeText).toHaveBeenCalledWith('Continue FEAT-shop-003 in Plan Atlas');
    await vi.waitFor(() => expect(get(toastMsg)?.text).toMatch(/copied/i));
  });
});
