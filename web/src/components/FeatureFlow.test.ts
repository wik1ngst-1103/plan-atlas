import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { get } from 'svelte/store';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { drawer } from '../lib/drawer';
import { makeFeature, makePlan } from '../lib/featureFlow.fixture';
import { highlightedRequirement } from '../lib/highlight';
import { setLocale } from '../lib/i18n';
import FeatureFlow from './FeatureFlow.svelte';

beforeEach(() => setLocale('en'));
afterEach(() => {
  cleanup();
  highlightedRequirement.set(null);
  drawer.close();
});

const node = (step: string) => document.querySelector<HTMLElement>(`[data-step="${step}"]`)!;

describe('FeatureFlow', () => {
  it('renders the current marker on the current step', () => {
    render(FeatureFlow, { feature: makeFeature(), plan: makePlan() });
    expect(node('implement').classList.contains('current')).toBe(true);
    expect(node('plan').classList.contains('current')).toBe(false);
    expect(screen.getByText('Current: Implement')).toBeTruthy();
    expect(node('implement').getAttribute('aria-label')).toContain('Current');
    // Skipped steps are dimmed and carry their reason.
    expect(node('clarify').classList.contains('skipped')).toBe(true);
    expect(node('clarify').querySelector('title')?.textContent).toContain('Spec is clear');
    // Flags show as warning badges.
    expect(screen.getByText(/Awaiting checklist review/)).toBeTruthy();
  });

  it('dims unrelated nodes when a requirement is highlighted', async () => {
    render(FeatureFlow, { feature: makeFeature(), plan: makePlan() });
    const chip = screen.getByRole('button', { name: /FR-003/ });
    await fireEvent.click(chip);
    expect(get(highlightedRequirement)).toBe('FR-003');
    const related = document.querySelector('[data-task="TASK-002"]')!;
    const unrelated = document.querySelector('[data-task="TASK-001"]')!;
    expect(related.classList.contains('dim')).toBe(false);
    expect(unrelated.classList.contains('dim')).toBe(true);
    expect(
      document.querySelector('[data-doc="docs/api-notes.md"]')!.classList.contains('dim'),
    ).toBe(false);
    expect(document.querySelector('[data-doc="research.md"]')!.classList.contains('dim')).toBe(
      true,
    );
    expect(node('converge').classList.contains('dim')).toBe(true);
    expect(node('implement').classList.contains('dim')).toBe(false);

    await fireEvent.click(screen.getByRole('button', { name: 'Clear highlight' }));
    expect(get(highlightedRequirement)).toBe(null);
    expect(unrelated.classList.contains('dim')).toBe(false);
  });

  it('marks requirements without a task and opens docs in the drawer', async () => {
    render(FeatureFlow, { feature: makeFeature(), plan: makePlan() });
    expect(screen.getByRole('button', { name: /FR-004/ }).textContent).toContain('no task yet');
    expect(screen.getByRole('button', { name: /FR-001/ }).textContent).not.toContain('no task yet');
    await fireEvent.click(screen.getByRole('button', { name: /research\.md/ }));
    expect(get(drawer)).toEqual([
      { type: 'doc', feature: 'P-003-product-reviews', path: 'research.md' },
    ]);
  });

  it('still lists the artifacts of a skipped step under its reason', () => {
    const f = makeFeature();
    f.spec.has_clarifications = true; // clarify is skipped in the fixture
    render(FeatureFlow, { feature: f, plan: makePlan() });
    const col = document.querySelector('[data-col="clarify"]')!;
    expect(col.classList.contains('skipped')).toBe(true);
    expect(col.textContent).toContain('Skipped: Spec is clear');
    expect(col.querySelector('[data-doc="spec.md"]')?.textContent).toContain('Clarifications');
    // analysis.md exists while analyze is skipped.
    expect(document.querySelector('[data-col="analyze"] [data-doc="analysis.md"]')).toBeTruthy();
  });

  it('shows "Nothing yet" under implement when it has no task to list', () => {
    const f = makeFeature();
    f.docs = f.docs.filter((d) => !d.task);
    const plan = makePlan();
    plan.tasks = plan.tasks.map((x) => ({ ...x, status: 'todo' as const }));
    render(FeatureFlow, { feature: f, plan });
    const col = document.querySelector('[data-col="implement"]')!;
    expect(col.querySelector('ul')).toBe(null);
    expect(col.textContent).toContain('Nothing yet');
  });
});
