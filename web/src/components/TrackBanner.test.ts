import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { makeFeature } from '../lib/featureFlow.fixture';
import { setLocale } from '../lib/i18n';
import TrackBanner from './TrackBanner.svelte';

const unconfirmed = () => {
  const f = makeFeature();
  f.meta.track = {
    proposed: ['clarify', 'checklist'],
    reasons: { clarify: 'Scope is vague', checklist: 'Touches the API', analyze: 'One story' },
    confirmed: false,
    confirmed_at: null,
  };
  return f;
};

beforeEach(() => setLocale('en'));
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe('TrackBanner', () => {
  it('confirm sends the edited track after unticking clarify', async () => {
    const f = unconfirmed();
    const fetchMock = vi.fn(() => Promise.resolve(new Response(JSON.stringify(f))));
    vi.stubGlobal('fetch', fetchMock);
    const onConfirmed = vi.fn();
    render(TrackBanner, { feature: f, onConfirmed });

    const clarify = screen.getByRole('checkbox', { name: /Clarify/ }) as HTMLInputElement;
    const checklist = screen.getByRole('checkbox', { name: /Checklist/ }) as HTMLInputElement;
    const analyze = screen.getByRole('checkbox', { name: /Analyze/ }) as HTMLInputElement;
    expect([clarify.checked, checklist.checked, analyze.checked]).toEqual([true, true, false]);
    expect(screen.getByText('Scope is vague')).toBeTruthy();

    await fireEvent.click(clarify);
    await fireEvent.click(screen.getByRole('button', { name: 'Confirm' }));

    expect(fetchMock).toHaveBeenCalledTimes(1);
    const [url, init] = fetchMock.mock.calls[0] as unknown as [string, RequestInit];
    expect(url).toBe('/api/features/P-003-product-reviews/track');
    expect(init.method).toBe('PATCH');
    expect(JSON.parse(init.body as string)).toEqual({ proposed: ['checklist'], confirmed: true });
    await waitFor(() => expect(onConfirmed).toHaveBeenCalledWith(f));
  });

  it('says "proposed additional steps" when the track was confirmed before', () => {
    const f = unconfirmed();
    f.meta.track.confirmed_at = '2026-12-01';
    setLocale('vi');
    render(TrackBanner, { feature: f });
    expect(screen.getByText('Đề xuất bổ sung bước')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Xác nhận' })).toBeTruthy();
  });

  it('keeps the user edits on a refetch with the same proposal, reseeds on a new one', async () => {
    const f = unconfirmed();
    const { rerender } = render(TrackBanner, { feature: f });
    const box = (name: RegExp) => screen.getByRole('checkbox', { name }) as HTMLInputElement;
    await fireEvent.click(box(/Clarify/));
    expect(box(/Clarify/).checked).toBe(false);

    await rerender({ feature: unconfirmed() }); // live refetch: same proposal, new object
    expect(box(/Clarify/).checked).toBe(false);

    const next = unconfirmed();
    next.meta.track.proposed = ['clarify', 'checklist', 'analyze'];
    await rerender({ feature: next });
    expect([box(/Clarify/).checked, box(/Analyze/).checked]).toEqual([true, true]);
  });
});
