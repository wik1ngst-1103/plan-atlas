import { cleanup, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { SpecChange } from '../lib/generated/SpecChange';
import { setLocale } from '../lib/i18n';
import SpecChanges from './SpecChanges.svelte';

beforeEach(() => setLocale('en'));
afterEach(cleanup);

const changes: SpecChange[] = [
  {
    at: '2026-12-04T09:00:00+07:00',
    reason: 'Limit cut to 1000',
    added: [],
    removed: [],
    changed: ['FR-002'],
  },
  {
    at: '2026-12-06T15:30:00+07:00',
    reason: 'Replies added',
    added: ['FR-007'],
    removed: ['FR-004'],
    changed: [],
  },
];

describe('SpecChanges', () => {
  it('lists changes newest first with reason and ids', () => {
    const { container } = render(SpecChanges, { changes });
    expect(container.querySelector('h2, h3')!.textContent).toContain('Changes after lock');
    const items = [...container.querySelectorAll('li.change')];
    expect(items).toHaveLength(2);
    expect(items[0].textContent).toContain('Replies added');
    expect(items[0].textContent).toContain('2026-12-06');
    expect(items[0].textContent).toContain('added FR-007');
    expect(items[0].textContent).toContain('removed FR-004');
    expect(items[1].textContent).toContain('Limit cut to 1000');
    expect(items[1].textContent).toContain('changed FR-002');
  });

  it('renders nothing without changes', () => {
    const { container } = render(SpecChanges, { changes: [] });
    expect(container.textContent?.trim()).toBe('');
  });
});
