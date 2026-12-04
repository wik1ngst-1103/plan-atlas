<script lang="ts">
  import { highlightRequirement } from '../lib/highlight';
  import { t } from '../lib/i18n';

  /**
   * Top banner of a fix plan (spec-lineage §8): "Fixes FEAT-shop-003 / FR-002", each linking
   * to the feature's Coverage tab with that requirement highlighted.
   */
  let { fixes }: { fixes: string[] } = $props();

  const enc = encodeURIComponent;
  const refs = $derived(
    fixes.map((f) => {
      const [feature, req] = f.split('/');
      return { feature, req: req ?? '' };
    }),
  );
</script>

<div class="fix-banner" role="note">
  <span class="lead">{$t('fixBanner.lead')}</span>
  {#each refs as r, i (i)}
    <a href="#/feature/{enc(r.feature)}/coverage" onclick={() => highlightRequirement(r.req)}>
      {r.feature} / {r.req}
    </a>
  {/each}
</div>

<style>
  .fix-banner {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
    align-items: baseline;
    border: 1px solid var(--line);
    background: var(--ok-soft);
    border-radius: 8px;
    padding: 8px 14px;
    margin-bottom: 14px;
    font-size: 13px;
  }
  .lead {
    font-weight: 600;
  }
  a {
    font-family: ui-monospace, monospace;
    color: var(--accent);
  }
</style>
