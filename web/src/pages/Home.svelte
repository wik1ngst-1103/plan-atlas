<script lang="ts">
  import PageHeader from '../components/PageHeader.svelte';
  import PlanTable from '../components/PlanTable.svelte';
  import { api } from '../lib/api';
  import type { FeatureSummary } from '../lib/generated/FeatureSummary';
  import type { PlanSummary } from '../lib/generated/PlanSummary';
  import { featureNumber } from '../lib/featureText';
  import { t } from '../lib/i18n';
  import { activity } from '../lib/live';
  import { liveFirst, runningCount } from '../lib/plans';
  import { projectColor } from '../lib/projectColor';
  import { onDataChange } from '../lib/refetch';
  import { setScope } from '../lib/scope';
  import { ensureTopics, topicLabels } from '../lib/topics';

  let plans = $state<PlanSummary[]>([]);
  let features = $state<FeatureSummary[]>([]);
  let loaded = $state(false);
  let error = $state<string | null>(null);

  /** One request: plan summaries already carry their tasks' names and statuses. */
  async function load() {
    try {
      const [p, f] = await Promise.all([
        api.get<PlanSummary[]>('/api/plans'),
        // Features lead the overview, but plans still show if this list fails.
        api.get<FeatureSummary[]>('/api/features').catch(() => [] as FeatureSummary[]),
      ]);
      plans = p;
      features = f;
      error = null;
    } catch (e) {
      error = (e as Error).message;
    }
    loaded = true;
  }

  $effect(() => {
    void load();
    ensureTopics();
    return onDataChange(() => void load());
  });

  const groups = $derived.by(() => {
    const names = [...new Set(plans.map((p) => p.project))].sort();
    return names.map((name) => ({
      name,
      plans: liveFirst(
        plans.filter((p) => p.project === name),
        $activity,
      ),
    }));
  });
  const taskTotal = $derived(plans.reduce((n, p) => n + p.task_count, 0));
  const doneTotal = $derived(plans.reduce((n, p) => n + p.done_count, 0));
  const running = $derived(runningCount($activity));
  const live = $derived(new Set($activity.filter((a) => a.agents.length).map((a) => a.plan_id)));
  const allPlans = $derived(liveFirst(plans, $activity));
</script>

<div class="page">
  <PageHeader title={$t('home.title')}>
    {#snippet meta()}<span>{$t('home.lead')}</span>{/snippet}
  </PageHeader>

  {#if error}
    <div class="empty">
      {$t('error.load', { message: error })}
      <button onclick={load}>{$t('error.retry')}</button>
    </div>
  {:else if !loaded}
    <p class="muted">{$t('common.loading')}</p>
  {:else if !plans.length}
    <div class="empty">{$t('home.empty')}</div>
  {:else}
    <div class="stats">
      <div class="stat"><b>{groups.length}</b><span>{$t('home.statProjects')}</span></div>
      <div class="stat"><b>{plans.length}</b><span>{$t('home.statPlans')}</span></div>
      <div class="stat"><b>{doneTotal}<i>/{taskTotal}</i></b><span>{$t('home.statDone')}</span></div>
      <div class="stat">
        <b class:run={running > 0}>{running}</b><span>{$t('home.statRunning')}</span>
      </div>
    </div>

    <h2 class="sec">{$t('home.projectsTitle')}</h2>
    <div class="tbl" role="table">
      <div class="tr th" role="row">
        <span role="columnheader">{$t('col.project')}</span>
        <span role="columnheader" class="r">{$t('col.plans')}</span>
        <span role="columnheader">{$t('col.progress')}</span>
        <span role="columnheader" class="r">{$t('col.tasks')}</span>
      </div>
      {#each groups as g (g.name)}
        {@const done = g.plans.reduce((n, p) => n + p.done_count, 0)}
        {@const total = g.plans.reduce((n, p) => n + p.task_count, 0)}
        <a class="tr" role="row" href="#/project/{encodeURIComponent(g.name)}" onclick={() => setScope(g.name)}>
          <span class="name" role="cell">
            <span class="swatch" style="background:{$projectColor(g.name)}"></span>{g.name}
            {#if g.plans.some((p) => live.has(p.id))}<span class="pulse"></span>{/if}
          </span>
          <span class="r num" role="cell">{g.plans.length}</span>
          <span role="cell"><span class="bar"><b style="width:{total ? (done / total) * 100 : 0}%"></b></span></span>
          <span class="r num" role="cell">{done}/{total}</span>
        </a>
      {/each}
    </div>

    {#if features.length}
      <h2 class="sec">{$t('home.featuresTitle')}</h2>
      <div class="tbl" role="table">
        <div class="tr fr th" role="row">
          <span role="columnheader">{$t('col.feature')}</span>
          <span role="columnheader">{$t('col.project')}</span>
          <span role="columnheader">{$t('col.status')}</span>
          <span role="columnheader">{$t('col.step')}</span>
          <span role="columnheader" class="r">{$t('col.verified')}</span>
        </div>
        {#each features as f (f.id)}
          {@const c = f.coverage}
          {@const reqs = c.uncovered + c.planned + c.claimed + c.implemented + c.verified}
          <a class="tr fr" role="row" href="#/feature/{encodeURIComponent(f.id)}/flow">
            <span class="name" role="cell"><span class="fnum">{featureNumber(f.feature)}</span><span class="ell">{f.title}</span></span>
            <span class="proj" role="cell"><span class="swatch" style="background:{$projectColor(f.project)}"></span><span class="ell">{f.project}</span></span>
            <span role="cell"><span class="status st-{f.status}">{$t(`feature.status.${f.status}`)}</span></span>
            <span class="step" role="cell">{f.current ? $t(`fstep.${f.current}`) : $t('feature.stepDone')}</span>
            <span class="r num" role="cell">{reqs ? `${c.verified}/${reqs}` : '–'}</span>
          </a>
        {/each}
      </div>
    {/if}

    <h2 class="sec">{$t('home.plansTitle')}</h2>
    <PlanTable plans={allPlans} labels={$topicLabels} showProject />
  {/if}
</div>

<style>
  .stats {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    border: 1px solid var(--line);
    border-radius: var(--r);
    background: var(--panel);
  }
  .stat {
    padding: 14px 18px 15px;
    min-width: 0;
  }
  .stat + .stat {
    border-left: 1px solid var(--line);
  }
  .stat b {
    display: block;
    font-family: var(--font-mono);
    font-size: 24px;
    font-weight: 500;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
    line-height: 1.3;
  }
  .stat b i {
    font-style: normal;
    color: var(--faint);
    font-size: 16px;
  }
  .stat b.run {
    color: var(--run);
  }
  .stat span {
    color: var(--mute);
    font-size: 12.5px;
  }
  h2.sec {
    font-size: 14px;
    font-weight: 600;
    margin: 36px 0 12px;
  }
  .tbl {
    border: 1px solid var(--line);
    border-radius: var(--r);
    background: var(--panel);
    overflow: hidden;
  }
  .tr {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 80px minmax(0, 240px) 96px;
    align-items: center;
    gap: 16px;
    min-height: 44px;
    padding: 6px 16px;
    border-top: 1px solid var(--line);
    color: var(--ink);
  }
  .th {
    min-height: 36px;
    border-top: 0;
    background: var(--bg);
    color: var(--faint);
    font-size: 12px;
    font-weight: 500;
  }
  a.tr:hover,
  a.tr:focus-visible {
    background: var(--raised);
    text-decoration: none;
    outline: none;
  }
  a.tr:focus-visible {
    box-shadow: inset 2px 0 0 var(--accent);
  }
  .name {
    display: flex;
    align-items: center;
    gap: 10px;
    font-weight: 500;
    min-width: 0;
  }
  .swatch {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 2px;
  }
  .pulse {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--run);
    box-shadow: 0 0 0 3px var(--run-soft);
  }
  .r {
    text-align: right;
  }
  .tr.fr {
    grid-template-columns: minmax(0, 1fr) 140px 120px 110px 80px;
  }
  .fnum {
    flex: none;
    font: 500 12px var(--font-mono);
    color: var(--faint);
  }
  .ell {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .proj {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    color: var(--mute);
    font-size: 13px;
  }
  .step {
    color: var(--mute);
    font-size: 13px;
  }
  .num {
    font: 12.5px var(--font-mono);
    color: var(--mute);
    font-variant-numeric: tabular-nums;
  }
  .bar {
    display: block;
    margin: 0;
  }
  .muted {
    color: var(--mute);
  }
  @media (max-width: 640px) {
    .stats {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .stat:nth-child(3) {
      border-left: 0;
    }
    .stat:nth-child(n + 3) {
      border-top: 1px solid var(--line);
    }
    .tr {
      grid-template-columns: minmax(0, 1fr) 40px 80px;
    }
    .tr > :nth-child(3) {
      display: none;
    }
    .tr.fr {
      grid-template-columns: minmax(0, 1fr) 72px;
    }
    .tr.fr > :nth-child(n + 2):not(:last-child) {
      display: none;
    }
  }
</style>
