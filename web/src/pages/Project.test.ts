import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { FeatureSummary } from '../lib/generated/FeatureSummary';
import { setLocale } from '../lib/i18n';
import Project from './Project.svelte';

const feature: FeatureSummary = {
  id: 'FEAT-shop-001',
  project: 'shop',
  feature: '001-reviews',
  title: 'Product reviews',
  kind: 'feature',
  status: 'active',
  current: 'plan',
  task_count: 0,
  done_count: 0,
  checklist_pending: false,
  proposal_pending: false,
  coverage: { uncovered: 0, planned: 0, claimed: 0, implemented: 0, verified: 0 },
};

const plan = (id: string, fixes: string[]) => ({
  id,
  project: 'shop',
  title: `Title ${id}`,
  tags: [],
  created: null,
  task_count: 1,
  done_count: 0,
  structured: true,
  warnings_count: 0,
  feature: null,
  fixes,
  tasks: [],
});
const open = [
  {
    id: 'PLAN-shop-021',
    kind: 'fix',
    title: 'Title PLAN-shop-021',
    step: null,
    done: 0,
    total: 1,
    last_activity: null,
  },
];
function stubPlans() {
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string) => {
      const body = url.startsWith('/api/features')
        ? [feature]
        : url.startsWith('/api/resume')
          ? { project: 'shop', open, selected: null, instructions: [] }
          : [plan('PLAN-shop-007', []), plan('PLAN-shop-021', ['FEAT-shop-001/FR-001'])];
      return new Response(JSON.stringify(body));
    }),
  );
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  location.hash = '';
});

describe('Project', () => {
  it('hides the plan count when the project only has features', async () => {
    setLocale('en');
    location.hash = '#/project/shop';
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string) => {
        const body = url.startsWith('/api/features') ? [feature] : [];
        return new Response(JSON.stringify(body));
      }),
    );
    const { container } = render(Project);
    expect(await screen.findByText('Product reviews')).toBeTruthy();
    expect(container.querySelector('p.lead')).toBeNull();
    expect(container.querySelectorAll('.grid').length).toBe(1);
  });

  it('overview shows the open work and the newest plans first', async () => {
    setLocale('en');
    location.hash = '#/project/shop';
    stubPlans();
    const { container } = render(Project);
    expect(await screen.findByText('Newest plans')).toBeTruthy();
    expect(container.querySelector('.open-work h2')!.textContent).toBe('In progress');
    expect(container.querySelector('.open-work li')!.textContent).toContain('PLAN-shop-021');
    const rows = [...container.querySelectorAll('a.tr .id')].map((e) => e.textContent);
    expect(rows).toEqual(['PLAN-shop-021', 'PLAN-shop-007']);
  });

  it('plans tab filters plans without a spec and by text', async () => {
    setLocale('en');
    location.hash = '#/project/shop/plans';
    stubPlans();
    const { container } = render(Project);
    const noSpec = await screen.findByText('No spec (1)');
    const ids = () => [...container.querySelectorAll('a.tr .id')].map((e) => e.textContent);
    expect(ids()).toEqual(['PLAN-shop-021', 'PLAN-shop-007']);
    await fireEvent.click(noSpec);
    expect(ids()).toEqual(['PLAN-shop-007']);
    await fireEvent.click(noSpec);
    await fireEvent.input(container.querySelector('input.search')!, { target: { value: '021' } });
    expect(ids()).toEqual(['PLAN-shop-021']);
  });
});
