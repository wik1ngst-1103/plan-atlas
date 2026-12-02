import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Checklist } from '../lib/generated/Checklist';
import { setLocale } from '../lib/i18n';
import ChecklistView from './ChecklistView.svelte';

const lists: Checklist[] = [
  {
    domain: 'ux',
    title: 'UX',
    items: [{ id: 'CHK001', text: 'Error states are described', checked: false, refs: ['FR-001'] }],
  },
];

beforeEach(() => setLocale('en'));
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe('ChecklistView', () => {
  it('checklist_click_patches_checked_true', async () => {
    const fetchMock = vi.fn(() => Promise.resolve(new Response(JSON.stringify({ meta: {} }))));
    vi.stubGlobal('fetch', fetchMock);
    render(ChecklistView, { featureId: 'P-001-a', checklists: lists });
    const box = screen.getByRole('checkbox') as HTMLInputElement;
    await fireEvent.click(box);
    expect(box.checked).toBe(true);
    expect(fetchMock).toHaveBeenCalledTimes(1);
    const [url, init] = fetchMock.mock.calls[0] as unknown as [string, RequestInit];
    expect(url).toBe('/api/features/P-001-a/checklists/ux/CHK001');
    expect(init.method).toBe('PATCH');
    expect(JSON.parse(init.body as string)).toEqual({ checked: true });
  });

  it('checklist_failure_reverts_checkbox', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() =>
        Promise.resolve(new Response(JSON.stringify({ error: 'boom' }), { status: 500 })),
      ),
    );
    render(ChecklistView, { featureId: 'P-001-a', checklists: lists });
    const box = screen.getByRole('checkbox') as HTMLInputElement;
    await fireEvent.click(box);
    await waitFor(() => expect(box.checked).toBe(false));
  });

  it('renders duplicate item ids without crashing', () => {
    const item = { id: 'CHK001', text: 'Twice', checked: false, refs: [] };
    render(ChecklistView, {
      featureId: 'P-001-a',
      checklists: [{ domain: 'ux', title: 'UX', items: [item, { ...item, text: 'Again' }] }],
    });
    expect(screen.getAllByRole('checkbox').length).toBe(2);
  });
});
