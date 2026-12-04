<script lang="ts">
  import { featureNumber, summaryFlags } from '../lib/featureText';
  import type { FeatureSummary } from '../lib/generated/FeatureSummary';
  import { t } from '../lib/i18n';
  import { navigate } from '../lib/router';

  /** A feature as a card: number, title, the step it is at, task progress and what needs attention. */
  let { feature }: { feature: FeatureSummary } = $props();

  const pct = $derived(feature.task_count ? (feature.done_count / feature.task_count) * 100 : 0);
  const flags = $derived(summaryFlags(feature));
  const cov = $derived(feature.coverage);
  const reqTotal = $derived(
    cov.uncovered + cov.planned + cov.claimed + cov.implemented + cov.verified,
  );
  const go = () => navigate({ page: 'feature', feature: feature.id, tab: 'flow' });
  const key = (e: KeyboardEvent) => {
    if (e.target === e.currentTarget && e.key === 'Enter') go();
  };
</script>

<div
  class="plan-card"
  role="link"
  tabindex="0"
  aria-label={$t('feature.cardOpen', { title: feature.title })}
  onclick={go}
  onkeydown={key}
>
  <div class="kind">{$t('feature.kind', { n: featureNumber(feature.feature) })}</div>
  <h3>
    {feature.title}
    {#if feature.kind === 'small'}<span class="badge">{$t('label.small')}</span>{/if}
  </h3>
  <div class="meta">
    <span class="status st-{feature.status}">{$t(`feature.status.${feature.status}`)}</span>
    <span>
      {feature.current
        ? $t('feature.stepNow', { step: $t(`fstep.${feature.current}`) })
        : $t('feature.stepDone')}
    </span>
  </div>
  {#if feature.task_count}
    <div class="bar"><b style="width:{pct}%"></b></div>
    <div class="meta">
      {$t('feature.tasksDone', { done: feature.done_count, total: feature.task_count })}
    </div>
  {/if}
  {#if reqTotal}
    <div class="meta">{$t('feature.verified', { verified: cov.verified, total: reqTotal })}</div>
  {/if}
  {#if flags.length}
    <div class="flags">
      {#each flags as f (f)}<span class="flag">{$t(`fflag.${f}`)}</span>{/each}
    </div>
  {/if}
</div>

<style>
  .flags {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 10px;
  }
  .flag {
    font-size: 12px;
    font-weight: 600;
    padding: 2px 9px;
    border-radius: 99px;
    color: var(--warn);
    background: var(--warn-soft);
  }
</style>
