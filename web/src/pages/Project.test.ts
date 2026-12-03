import { cleanup, render, screen } from '@testing-library/svelte';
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

  it('shows the open work and groups plans without a spec', async () => {
    setLocale('en');
    location.hash = '#/project/shop';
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
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string) => {
        const body = url.startsWith('/api/features')
          ? [feature]
          : url.startsWith('/api/resume')
            ? { project: 'shop', open, selected: null, instructions: [] }
            : [plan('PLAN-shop-021', ['FEAT-shop-001/FR-001']), plan('PLAN-shop-007', [])];
        return new Response(JSON.stringify(body));
      }),
    );
    const { container } = render(Project);
    expect(await screen.findByText('No spec (1)')).toBeTruthy();
    expect(container.querySelector('.open-work h2')!.textContent).toBe('In progress');
    expect(container.querySelector('.open-work li')!.textContent).toContain('PLAN-shop-021');
  });
});
