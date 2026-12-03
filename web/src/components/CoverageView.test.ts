import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { coverageFeature, coveragePlan } from '../lib/coverage.fixture';
import { setLocale } from '../lib/i18n';
import CoverageView from './CoverageView.svelte';

beforeEach(() => setLocale('en'));
afterEach(cleanup);

function show(over = {}) {
  const onConfirm = vi.fn();
  const onOpenTask = vi.fn();
  const r = render(CoverageView, {
    feature: coverageFeature(over),
    plan: coveragePlan(),
    onConfirm,
    onOpenTask,
  });
  return { ...r, onConfirm, onOpenTask };
}

describe('CoverageView', () => {
  it('shows the counts summary', () => {
    const base = coverageFeature();
    const { container } = show({
      derived: {
        ...base.derived,
        coverage: {
          ...base.derived.coverage,
          counts: { uncovered: 1, planned: 1, claimed: 1, implemented: 2, verified: 7 },
        },
      },
    });
    const summary = container.querySelector('.summary')!.textContent!;
    expect(summary).toContain('7 / 12');
    expect(summary).toContain('2 implemented');
    expect(summary).toContain('1 uncovered');
  });

  it('renders each check command verbatim', () => {
    const { container } = show();
    const codes = [...container.querySelectorAll('code')].map((c) => c.textContent);
    expect(codes).toContain('cargo test review || true');
    expect(codes).toContain('yarn lint');
  });

  it('prints observed/declared as words', () => {
    show();
    expect(screen.getAllByText('observed').length).toBeGreaterThan(0);
    expect(screen.getAllByText('declared').length).toBeGreaterThan(0);
  });

  it('calls onConfirm(id, true) from Confirm and (id, false) from Revoke', async () => {
    const { onConfirm, container } = show();
    const confirm = container.querySelector('[data-req="FR-003"] button.confirm')!;
    expect(confirm.textContent).toContain('Confirm');
    await fireEvent.click(confirm);
    expect(onConfirm).toHaveBeenCalledWith('FR-003', true);
    const revoke = container.querySelector('[data-req="SC-001"] button.confirm')!;
    expect(revoke.textContent).toContain('Revoke');
    await fireEvent.click(revoke);
    expect(onConfirm).toHaveBeenCalledWith('SC-001', false);
  });

  it('has no confirm-all button', () => {
    const { container } = show();
    const buttons = [...container.querySelectorAll('button')].map((b) => b.textContent ?? '');
    expect(buttons.some((b) => /all/i.test(b))).toBe(false);
    // One Confirm/Revoke per requirement, nothing more.
    expect(container.querySelectorAll('button.confirm')).toHaveLength(4);
  });

  it('always shows the footnote about what verified means', () => {
    const { container } = show({
      derived: {
        ...coverageFeature().derived,
        coverage: {
          requirements: [],
          counts: { uncovered: 0, planned: 0, claimed: 0, implemented: 0, verified: 0 },
        },
      },
    });
    expect(container.querySelector('.footnote')!.textContent).toMatch(/does not prove/i);
    setLocale('vi');
    cleanup();
    const vi = show();
    expect(vi.container.querySelector('.footnote')!.textContent).toMatch(/không chứng minh/i);
  });

  it('opens a task and jumps to a requirement', async () => {
    const { onOpenTask, container } = show();
    await fireEvent.click(container.querySelector('[data-req="FR-001"] button.task')!);
    expect(onOpenTask).toHaveBeenCalledWith('TASK-001');
  });
});
