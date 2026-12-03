import { cleanup, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { setLocale } from '../lib/i18n';
import { OPEN } from '../lib/resume.fixture';
import OpenWork from './OpenWork.svelte';

beforeEach(() => setLocale('en'));
afterEach(cleanup);

describe('OpenWork', () => {
  it('lists open work with kind labels and progress', () => {
    const { container } = render(OpenWork, { items: OPEN });
    expect(container.querySelector('h2')!.textContent).toContain('In progress');
    const rows = [...container.querySelectorAll('li')];
    expect(rows).toHaveLength(3);
    expect(rows[0].textContent).toContain('Product reviews');
    expect(rows[0].textContent).toContain('feature');
    expect(rows[0].textContent).toContain('14/32');
    expect(rows[1].textContent).toContain('small spec');
    expect(rows[2].textContent).toContain('fix');
    expect(rows[2].textContent).toContain('1/2');
    const links = [...container.querySelectorAll('a')].map((a) => a.getAttribute('href'));
    expect(links).toEqual([
      '#/feature/FEAT-shop-003/flow',
      '#/feature/FEAT-shop-014/flow',
      '#/plan/PLAN-shop-021/flow',
    ]);
  });

  it('renders nothing when there is no open work', () => {
    const { container } = render(OpenWork, { items: [] });
    expect(container.textContent?.trim()).toBe('');
  });
});
