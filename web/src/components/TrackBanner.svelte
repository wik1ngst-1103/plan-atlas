<script lang="ts">
  import { api } from '../lib/api';
  import type { Feature } from '../lib/generated/Feature';
  import type { OptStep } from '../lib/generated/OptStep';
  import { t } from '../lib/i18n';
  import { toast } from '../lib/toast';

  /**
   * The proposed track waiting for the user: one toggle per optional step (pre-set from the
   * proposal, with Claude's reason) and Confirm, which writes the whole track back.
   */
  let {
    feature,
    onConfirmed = () => {},
  }: { feature: Feature; onConfirmed?: (f: Feature) => void } = $props();

  const OPT: OptStep[] = ['clarify', 'checklist', 'analyze'];
  const track = $derived(feature.meta.track);

  let picked = $state<Record<OptStep, boolean>>({
    clarify: false,
    checklist: false,
    analyze: false,
  });
  let saving = $state(false);
  // Seed the toggles only when the proposal itself changes, so a live refetch with the same
  // proposal keeps the user's edits.
  let seeded = '';
  $effect(() => {
    const p = track.proposed;
    const key = OPT.filter((s) => p.includes(s)).join(',');
    if (key === seeded) return;
    seeded = key;
    picked = {
      clarify: p.includes('clarify'),
      checklist: p.includes('checklist'),
      analyze: p.includes('analyze'),
    };
  });

  async function confirm() {
    saving = true;
    try {
      const f = await api.patch<Feature>(
        `/api/features/${encodeURIComponent(feature.meta.id)}/track`,
        {
          proposed: OPT.filter((s) => picked[s]),
          confirmed: true,
        },
      );
      onConfirmed(f);
    } catch (e) {
      toast($t('track.failed', { message: (e as Error).message }), { error: true });
    } finally {
      saving = false;
    }
  }
</script>

<section class="banner" aria-labelledby="track-title">
  <h3 id="track-title">{$t(track.confirmed_at ? 'track.titleMore' : 'track.title')}</h3>
  <p class="lead">{$t('track.lead')}</p>
  <div class="opts">
    {#each OPT as s (s)}
      <label class="opt" class:on={picked[s]}>
        <input type="checkbox" bind:checked={picked[s]} />
        <span>
          <b>{$t(`fstep.${s}`)}</b>
          {#if track.reasons[s]}<small>{track.reasons[s]}</small>{/if}
        </span>
      </label>
    {/each}
  </div>
  <button class="primary" disabled={saving} onclick={confirm}>{$t('track.confirm')}</button>
</section>

<style>
  .banner {
    margin-top: 20px;
    padding: 14px 18px 16px;
    border: 1px solid color-mix(in srgb, var(--warn) 40%, transparent);
    border-radius: var(--r-lg);
    background: linear-gradient(var(--warn-soft), var(--warn-soft)), var(--panel);
    max-width: 1010px;
  }
  h3 {
    margin: 0 0 4px;
    font-size: 15px;
  }
  .lead {
    margin: 0 0 12px;
    font-size: 13px;
    color: var(--mute);
  }
  .opts {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-bottom: 12px;
  }
  .opt {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    flex: 1 1 220px;
    padding: 8px 12px;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--panel);
    cursor: pointer;
  }
  .opt.on {
    border-color: var(--accent);
  }
  .opt input {
    margin-top: 3px;
  }
  .opt small {
    display: block;
    color: var(--mute);
    font-size: 12px;
  }
  .primary {
    background: var(--accent-strong);
    border-color: var(--accent-strong);
    color: var(--accent-ink);
    font-weight: 600;
  }
  .primary:disabled {
    opacity: 0.6;
  }
</style>
