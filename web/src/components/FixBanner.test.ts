import { cleanup, fireEvent, render } from '@testing-library/svelte';
import { get } from 'svelte/store';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { highlightedRequirement } from '../lib/highlight';
import { setLocale } from '../lib/i18n';
import FixBanner from './FixBanner.svelte';

beforeEach(() => setLocale('en'));
afterEach(() => {
  cleanup();
  highlightedRequirement.set(null);
});

describe('FixBanner', () => {
  it('names the feature and requirement the plan fixes', async () => {
    const { container } = render(FixBanner, {
      fixes: ['FEAT-shop-003/FR-002', 'FEAT-shop-003/SC-001'],
    });
    expect(container.textContent).toContain('Fixes');
    const links = [...container.querySelectorAll('a')];
    expect(links.map((a) => a.textContent?.trim())).toEqual([
      'FEAT-shop-003 / FR-002',
      'FEAT-shop-003 / SC-001',
    ]);
    expect(links[0].getAttribute('href')).toBe('#/feature/FEAT-shop-003/coverage');
    await fireEvent.click(links[1]);
    expect(get(highlightedRequirement)).toBe('SC-001');
  });
});
