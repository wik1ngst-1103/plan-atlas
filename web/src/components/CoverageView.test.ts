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

  it('links the fix plans of a requirement and marks open ones as being fixed', () => {
    const base = coverageFeature();
    const reqs = base.derived.coverage.requirements.map((r) =>
      r.id === 'FR-003'
        ? {
            ...r,
            fix_plans: ['PLAN-p-021', 'PLAN-p-009'],
            tasks: [...r.tasks, 'PLAN-p-021/TASK-001'],
          }
        : r,
    );
    const { container } = show({
      derived: { ...base.derived, coverage: { ...base.derived.coverage, requirements: reqs } },
      fix_plans: [
        {
          plan_id: 'PLAN-p-009',
          title: 'Old fix',
          fixes: ['P-003-product-reviews/FR-003'],
          done: 1,
          total: 1,
        },
        {
          plan_id: 'PLAN-p-021',
          title: 'Fix rate',
          fixes: ['P-003-product-reviews/FR-003'],
          done: 0,
          total: 2,
        },
      ],
    });
    const row = container.querySelector('[data-req="FR-003"]')!;
    const links = [...row.querySelectorAll('a.fix')];
    expect(links.map((a) => a.textContent?.trim())).toEqual(['PLAN-p-021', 'PLAN-p-009']);
    expect(links[0].getAttribute('href')).toBe('#/plan/PLAN-p-021/flow');
    const open = row.querySelectorAll('.being-fixed');
    expect(open).toHaveLength(1);
    expect(open[0].textContent).toContain('being fixed');
    // Fix-plan tasks are reached through the plan link, not as main-plan task buttons.
    const tasks = [...row.querySelectorAll('button.task')].map((b) => b.textContent);
    expect(tasks).toEqual(['TASK-002']);
  });

  it('shows when a requirement changed', () => {
    const base = coverageFeature();
    const reqs = base.derived.coverage.requirements.map((r) =>
      r.id === 'FR-001' ? { ...r, changed_at: '2026-12-05T09:00:00+07:00' } : r,
    );
    const { container } = show({
      derived: { ...base.derived, coverage: { ...base.derived.coverage, requirements: reqs } },
    });
    expect(container.querySelector('[data-req="FR-001"] .changed')!.textContent).toContain(
      'changed on 2026-12-05',
    );
    expect(container.querySelector('[data-req="FR-003"] .changed')).toBeNull();
  });

  it('disables Confirm while a fix plan is open', async () => {
    const base = coverageFeature();
    const reqs = base.derived.coverage.requirements.map((r) =>
      r.id === 'FR-003' ? { ...r, state: 'planned' as const, fix_plans: ['PLAN-p-021'] } : r,
    );
    const { container, onConfirm } = show({
      derived: { ...base.derived, coverage: { ...base.derived.coverage, requirements: reqs } },
      fix_plans: [
        {
          plan_id: 'PLAN-p-021',
          title: 'Fix',
          fixes: ['P-003-product-reviews/FR-003'],
          done: 0,
          total: 1,
        },
      ],
    });
    const b = container.querySelector('[data-req="FR-003"] button.confirm') as HTMLButtonElement;
    expect(b.disabled).toBe(true);
    expect(b.title).toMatch(/fix plan/i);
    await fireEvent.click(b);
    expect(onConfirm).not.toHaveBeenCalled();
    const other = container.querySelector(
      '[data-req="FR-001"] button.confirm',
    ) as HTMLButtonElement;
    expect(other.disabled).toBe(false);
  });

  it('opens a task and jumps to a requirement', async () => {
    const { onOpenTask, container } = show();
    await fireEvent.click(container.querySelector('[data-req="FR-001"] button.task')!);
    expect(onOpenTask).toHaveBeenCalledWith('TASK-001');
  });
});
