<script lang="ts">
  import FeatureCard from '../components/FeatureCard.svelte';
  import OpenWorkList from '../components/OpenWork.svelte';
  import PlanCard from '../components/PlanCard.svelte';
  import { api } from '../lib/api';
  import type { FeatureSummary } from '../lib/generated/FeatureSummary';
  import type { OpenWork } from '../lib/generated/OpenWork';
  import type { ResumeBrief } from '../lib/generated/ResumeBrief';
  import type { PlanSummary } from '../lib/generated/PlanSummary';
  import { t } from '../lib/i18n';
  import { activity } from '../lib/live';
  import { liveFirst } from '../lib/plans';
  import { projectColor } from '../lib/projectColor';
  import { onDataChange } from '../lib/refetch';
  import { route } from '../lib/router';
  import { ensureTopics, topicLabels } from '../lib/topics';

  const name = $derived($route.page === 'project' ? $route.project : '');
  let plans = $state<PlanSummary[]>([]);
  let features = $state<FeatureSummary[]>([]);
  let open = $state<OpenWork[]>([]);
  let loaded = $state(false);
  let error = $state<string | null>(null);

  async function load(project: string) {
    try {
      const q = encodeURIComponent(project);
      const [p, f, r] = await Promise.all([
        api.get<PlanSummary[]>(`/api/plans?project=${q}&standalone=1`),
        api.get<FeatureSummary[]>(`/api/features?project=${q}`),
        // The open-work list is a convenience: the page still loads without it.
        api.get<ResumeBrief>(`/api/resume?project=${q}`).catch(() => null),
      ]);
      if (project !== name) return;
      plans = p;
      features = f;
      open = r?.open ?? [];
      error = null;
    } catch (e) {
      error = (e as Error).message;
    }
    loaded = true;
  }

  $effect(() => {
    const project = name;
    loaded = false;
    void load(project);
    ensureTopics();
    return onDataChange(() => void load(project));
  });

  const sorted = $derived(liveFirst(plans, $activity));
  // Plans linked to no spec (old and imported ones) are grouped apart (spec-lineage §8).
  const linked = $derived(sorted.filter((p) => p.feature || p.fixes.length));
  const unlinked = $derived(sorted.filter((p) => !p.feature && !p.fixes.length));
  const total = $derived(plans.reduce((n, p) => n + p.task_count, 0));
  const done = $derived(plans.reduce((n, p) => n + p.done_count, 0));
</script>

<div class="page">
  <div class="kind">
    <span class="dot" style="background:{$projectColor(name)}"></span>{$t('project.kind')}
  </div>
  <h1 class="page-title">{name}</h1>
  {#if error}
    <div class="empty">
      {$t('error.load', { message: error })}
      <button onclick={() => load(name)}>{$t('error.retry')}</button>
    </div>
  {:else if !loaded}
    <p class="lead">{$t('common.loading')}</p>
  {:else if !plans.length && !features.length}
    <p class="lead">{$t('project.empty')}</p>
  {:else}
    <OpenWorkList items={open} />
    {#if features.length}
      <h2 class="sect">{$t('feature.listTitle')}</h2>
      <div class="grid fgrid">
        {#each features as f (f.id)}
          <FeatureCard feature={f} />
        {/each}
      </div>
    {/if}
    {#if plans.length && features.length}
      <h2 class="sect">{$t('feature.standalonePlans')}</h2>
    {/if}
    {#if plans.length}
      <p class="lead">
        {$t('project.lead', {
          plans:
            plans.length === 1
              ? $t('project.planCountOne')
              : $t('project.planCount', { n: plans.length }),
          done,
          total,
        })}
      </p>
      {#if linked.length}
        <div class="grid">
          {#each linked as p (p.id)}
            <PlanCard plan={p} labels={$topicLabels} />
          {/each}
        </div>
      {/if}
      {#if unlinked.length}
        {#if linked.length || features.length}
          <h2 class="sect">{$t('project.noSpec', { n: unlinked.length })}</h2>
        {/if}
        <div class="grid">
          {#each unlinked as p (p.id)}
            <PlanCard plan={p} labels={$topicLabels} />
          {/each}
        </div>
      {/if}
    {/if}
  {/if}
</div>

<style>
  .sect {
    font-size: 18px;
    margin: 24px 0 12px;
  }
  .fgrid {
    margin-bottom: 8px;
  }
</style>
