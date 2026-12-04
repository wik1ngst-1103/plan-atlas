import { cleanup, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it } from 'vitest';
import type { FeatureSummary } from '../lib/generated/FeatureSummary';
import { setLocale } from '../lib/i18n';
import FeatureCard from './FeatureCard.svelte';

const feature: FeatureSummary = {
  id: 'P-001-login',
  project: 'p',
  feature: '001-login',
  title: 'User login',
  kind: 'feature',
  status: 'active',
  current: 'checklist',
  task_count: 4,
  done_count: 1,
  checklist_pending: true,
  proposal_pending: false,
  coverage: { uncovered: 0, planned: 0, claimed: 0, implemented: 0, verified: 0 },
};

afterEach(cleanup);

describe('FeatureCard', () => {
  it('feature_card_shows_checklist_pending_flag', () => {
    setLocale('en');
    render(FeatureCard, { feature });
    expect(screen.getByText('Awaiting checklist review')).toBeTruthy();
    expect(screen.getByText('User login')).toBeTruthy();
    expect(screen.getByText('1/4 tasks done')).toBeTruthy();
  });

  it('feature_card_vietnamese_flag', () => {
    setLocale('vi');
    render(FeatureCard, { feature });
    expect(screen.getByText('Chờ duyệt checklist')).toBeTruthy();
    setLocale('en');
  });

  it('shows verified/total requirements', () => {
    setLocale('en');
    render(FeatureCard, {
      feature: {
        ...feature,
        coverage: { uncovered: 1, planned: 2, claimed: 1, implemented: 1, verified: 7 },
      },
    });
    expect(screen.getByText('7/12 verified')).toBeTruthy();
  });

  it('hides the counter when the spec has no requirements', () => {
    setLocale('en');
    const { container } = render(FeatureCard, { feature });
    expect(container.textContent).not.toMatch(/verified/);
  });

  it('labels a small spec', () => {
    setLocale('en');
    render(FeatureCard, { feature: { ...feature, kind: 'small' } });
    expect(screen.getByText('Small spec')).toBeTruthy();
    cleanup();
    render(FeatureCard, { feature });
    expect(screen.queryByText('Small spec')).toBeNull();
  });
});
