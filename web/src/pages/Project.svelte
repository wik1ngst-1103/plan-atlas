<script lang="ts">
  import FeatureCard from '../components/FeatureCard.svelte';
  import OpenWorkList from '../components/OpenWork.svelte';
  import Icon from '../components/Icon.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import PlanTable from '../components/PlanTable.svelte';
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
  const tab = $derived(($route.page === 'project' && $route.tab) || 'overview');
  const base = $derived(`#/project/${encodeURIComponent(name)}`);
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
  <PageHeader title={name}>
    {#snippet kind()}
      <span class="swatch" style="background:{$projectColor(name)}"></span>{$t('project.kind')}
    {/snippet}
    {#snippet meta()}
      {#if loaded && !error}
        {#if features.length}<span>{$t('feature.listTitle')} <b class="num">{features.length}</b></span>{/if}
        {#if plans.length}
          <span>{$t('nav.plans')} <b class="num">{plans.length}</b></span>
          <span>{$t('project.tasksDone', { done, total })}</span>
        {/if}
      {/if}
    {/snippet}
    {#snippet tabs()}
      <a href={base} aria-current={tab === 'overview' ? 'page' : undefined}
        ><Icon name="overview" size={15} />{$t('project.tabOverview')}</a
      >
      <a href="{base}/features" aria-current={tab === 'features' ? 'page' : undefined}
        ><Icon name="feature" size={15} />{$t('nav.features')}<span class="count">{features.length}</span></a
      >
      <a href="{base}/plans" aria-current={tab === 'plans' ? 'page' : undefined}
        ><Icon name="file" size={15} />{$t('nav.plans')}<span class="count">{plans.length}</span></a
      >
    {/snippet}
  </PageHeader>

  {#if error}
    <div class="empty">
      {$t('error.load', { message: error })}
      <button onclick={() => load(name)}>{$t('error.retry')}</button>
    </div>
  {:else if !loaded}
    <p class="muted">{$t('common.loading')}</p>
  {:else if !plans.length && !features.length}
    <div class="empty">{$t('project.empty')}</div>
  {:else}
    {#if tab === 'overview'}
      <OpenWorkList items={open} />
    {/if}
    {#if tab !== 'plans' && features.length}
      {#if tab === 'overview'}<h2 class="sect">{$t('feature.listTitle')}</h2>{/if}
      <div class="grid fgrid">
        {#each features as f (f.id)}
          <FeatureCard feature={f} />
        {/each}
      </div>
    {/if}
    {#if tab !== 'features' && plans.length}
      {#if linked.length}
        {#if tab === 'overview' && features.length}<h2 class="sect">{$t('feature.standalonePlans')}</h2>{/if}
        <PlanTable plans={linked} labels={$topicLabels} />
      {/if}
      {#if unlinked.length}
        {#if linked.length || features.length}
          <h2 class="sect">{$t('project.noSpec', { n: unlinked.length })}</h2>
        {/if}
        <PlanTable plans={unlinked} labels={$topicLabels} />
      {/if}
    {/if}
    {#if tab === 'features' && !features.length}
      <div class="empty">{$t('project.empty')}</div>
    {/if}
  {/if}
</div>

<style>
  .sect {
    font-size: 14px;
    font-weight: 600;
    margin: 32px 0 12px;
  }
  .swatch {
    width: 10px;
    height: 10px;
    border-radius: 2px;
  }
  .num {
    font: 500 13px var(--font-mono);
    color: var(--ink);
  }
  .muted {
    color: var(--mute);
  }
</style>
