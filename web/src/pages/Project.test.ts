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
});
