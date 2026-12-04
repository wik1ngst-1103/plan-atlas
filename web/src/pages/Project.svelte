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
  import { mapTopic } from '../lib/mapFocus';
  import { planStatus } from '../lib/plans';
  import { projectColor } from '../lib/projectColor';
  import { onDataChange } from '../lib/refetch';
  import { navigate, route } from '../lib/router';
  import { ensureTopics, topicLabels } from '../lib/topics';

  /**
   * One project, three views with distinct jobs:
   * overview = where the project stands (numbers, open work, newest plans, topics);
   * plans = every plan, to find, filter and sort; features = the specs.
   */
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

  const live = $derived(new Set($activity.filter((a) => a.agents.length).map((a) => a.plan_id)));
  type State = 'in_progress' | 'todo' | 'done' | 'none';
  const stateOf = (p: PlanSummary): State =>
    planStatus(
      p.done_count,
      p.task_count,
      live.has(p.id) || p.tasks.some((x) => x.status !== 'todo'),
    ) ?? 'none';
  const counts = $derived.by(() => {
    const c: Record<State, number> = { in_progress: 0, todo: 0, done: 0, none: 0 };
    for (const p of plans) c[stateOf(p)]++;
    return c;
  });
  const total = $derived(plans.reduce((n, p) => n + p.task_count, 0));
  const done = $derived(plans.reduce((n, p) => n + p.done_count, 0));
  const unlinkedCount = $derived(plans.filter((p) => !p.feature && !p.fixes.length).length);

  /** Topics this project's plans carry, most used first (kind-of-work tags are left out). */
  const topicUse = $derived.by(() => {
    const n = new Map<string, number>();
    for (const p of plans)
      for (const g of p.tags) if (!g.startsWith('type/')) n.set(g, (n.get(g) ?? 0) + 1);
    return [...n].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).slice(0, 12);
  });
  const topicName = (tag: string) => $topicLabels[tag] ?? tag.split('/').pop() ?? tag;
  const showTopic = (tag: string) => {
    mapTopic.set(tag);
    navigate({ page: 'map' });
  };

  // Plans tab: find and filter; the table itself sorts.
  let query = $state('');
  let status = $state<State | 'all'>('all');
  let specOnly = $state<'all' | 'unlinked'>('all');
  const filtered = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return plans.filter(
      (p) =>
        (status === 'all' || stateOf(p) === status) &&
        (specOnly === 'all' || (!p.feature && !p.fixes.length)) &&
        (!q || p.title.toLowerCase().includes(q) || p.id.toLowerCase().includes(q)),
    );
  });
  const STATES: State[] = ['in_progress', 'todo', 'done', 'none'];
  const LATEST = 5;
</script>

<div class="page">
  <PageHeader title={name}>
    {#snippet kind()}
      <span class="swatch" style="background:{$projectColor(name)}"></span>{$t('project.kind')}
    {/snippet}
    {#snippet meta()}
      {#if loaded && !error}
        {#if features.length}<span>
            {$t('feature.listTitle')} <b class="num">{features.length}</b>
          </span>{/if}
        {#if plans.length}
          <span>{$t('nav.plans')} <b class="num">{plans.length}</b></span>
          <span>{$t('project.tasksDone', { done, total })}</span>
        {/if}
      {/if}
    {/snippet}
    {#snippet tabs()}
      <a href={base} aria-current={tab === 'overview' ? 'page' : undefined}>
        <Icon name="overview" size={15} />{$t('project.tabOverview')}
      </a>
      <a href="{base}/features" aria-current={tab === 'features' ? 'page' : undefined}>
        <Icon name="feature" size={15} />{$t('nav.features')}<span class="count">
          {features.length}
        </span>
      </a>
      <a href="{base}/plans" aria-current={tab === 'plans' ? 'page' : undefined}>
        <Icon name="file" size={15} />{$t('nav.plans')}<span class="count">{plans.length}</span>
      </a>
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
  {:else if tab === 'overview'}
    <p class="intro">{$t('project.overviewIntro')}</p>
    {#if plans.length}
      <div class="stats">
        <div class="stat"><b>{plans.length}</b><span>{$t('home.statPlans')}</span></div>
        <div class="stat">
          <b class:run={counts.in_progress > 0}>{counts.in_progress}</b><span>
            {$t('planStatus.in_progress')}
          </span>
        </div>
        <div class="stat"><b>{counts.done}</b><span>{$t('planStatus.done')}</span></div>
        <div class="stat wide">
          <b>{done}<i>/{total}</i></b>
          <span>{$t('home.statDone')}</span>
          <span class="bar"><b style="width:{total ? (done / total) * 100 : 0}%"></b></span>
        </div>
      </div>
    {/if}

    {#if open.length}
      <div class="block"><OpenWorkList items={open} /></div>
    {/if}

    {#if plans.length}
      <div class="sect-head">
        <h2 class="sect">{$t('project.latestPlans')}</h2>
        <a href="{base}/plans">{$t('project.allPlansLink', { n: plans.length })} →</a>
      </div>
      <PlanTable {plans} labels={$topicLabels} limit={LATEST} />
    {/if}

    {#if features.length}
      <div class="sect-head">
        <h2 class="sect">{$t('feature.listTitle')}</h2>
        {#if features.length > 6}<a href="{base}/features">
            {$t('project.allFeaturesLink', { n: features.length })} →
          </a>{/if}
      </div>
      <div class="grid fgrid">
        {#each features.slice(0, 6) as f (f.id)}
          <FeatureCard feature={f} />
        {/each}
      </div>
    {/if}

    {#if topicUse.length}
      <div class="sect-head">
        <h2 class="sect">{$t('project.topicsTitle')}</h2>
        <a href="#/map">{$t('project.mapLink')} →</a>
      </div>
      <div class="topics">
        {#each topicUse as [tag, n] (tag)}
          <button class="topic" onclick={() => showTopic(tag)} title={$t('project.topicOnMap')}>
            {topicName(tag)}<span>{n}</span>
          </button>
        {/each}
      </div>
    {/if}
  {:else if tab === 'plans'}
    <p class="intro">{$t('project.plansIntro')}</p>
    {#if plans.length}
      <PlanTable plans={filtered} labels={$topicLabels}>
        {#snippet toolbar()}
          <input
            class="search"
            type="search"
            placeholder={$t('project.filterPlaceholder')}
            bind:value={query}
          />
          <div class="seg" role="group" aria-label={$t('col.status')}>
            <button aria-pressed={status === 'all'} onclick={() => (status = 'all')}>
              {$t('project.filterAll')}<span>{plans.length}</span>
            </button>
            {#each STATES as s (s)}
              {#if counts[s]}
                <button
                  aria-pressed={status === s}
                  onclick={() => (status = status === s ? 'all' : s)}
                >
                  {s === 'none' ? $t('plan.noTaskList') : $t(`planStatus.${s}`)}<span>
                    {counts[s]}
                  </span>
                </button>
              {/if}
            {/each}
          </div>
          {#if unlinkedCount && unlinkedCount < plans.length}
            <button
              class="chipbtn"
              aria-pressed={specOnly === 'unlinked'}
              onclick={() => (specOnly = specOnly === 'unlinked' ? 'all' : 'unlinked')}
              title={$t('label.noSpecHint')}
            >
              {$t('project.noSpec', { n: unlinkedCount })}
            </button>
          {/if}
        {/snippet}
      </PlanTable>
      {#if !filtered.length}
        <div class="empty nomatch">{$t('project.noMatch')}</div>
      {/if}
    {:else}
      <div class="empty">{$t('project.empty')}</div>
    {/if}
  {:else}
    <p class="intro">{$t('project.featuresIntro')}</p>
    {#if features.length}
      <div class="grid fgrid">
        {#each features as f (f.id)}
          <FeatureCard feature={f} />
        {/each}
      </div>
    {:else}
      <div class="empty">{$t('project.noFeatures')}</div>
    {/if}
  {/if}
</div>

<style>
  .intro {
    color: var(--mute);
    font-size: 13px;
    margin: 0 0 16px;
  }
  .sect-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    margin: 32px 0 12px;
  }
  .sect-head a {
    font-size: 13px;
  }
  .sect {
    font-size: 14px;
    font-weight: 600;
    margin: 0;
  }
  .block {
    margin-top: 28px;
  }
  .stats {
    display: grid;
    grid-template-columns: 0.8fr 1fr 0.9fr 1.5fr;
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
  .stat > b {
    display: block;
    font-family: var(--font-mono);
    font-size: 24px;
    font-weight: 500;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
    line-height: 1.3;
  }
  .stat > b i {
    font-style: normal;
    color: var(--faint);
    font-size: 16px;
  }
  .stat > b.run {
    color: var(--run);
  }
  .stat > span:not(.bar) {
    color: var(--mute);
    font-size: 12.5px;
  }
  .stat .bar {
    display: block;
    margin: 8px 0 0;
  }
  .topics {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .topic {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 5px 10px;
    border: 1px solid var(--line);
    border-radius: var(--r);
    background: var(--panel);
    font-size: 13px;
  }
  .topic:hover {
    border-color: var(--accent);
  }
  .topic span {
    font: 11.5px var(--font-mono);
    color: var(--faint);
  }
  .search {
    flex: 1 1 220px;
    max-width: 320px;
    padding: 5px 10px;
    font-size: 13px;
    background: var(--panel);
    border: 1px solid var(--line-strong);
    border-radius: var(--r);
  }
  .seg {
    display: inline-flex;
    flex-wrap: wrap;
    border: 1px solid var(--line-strong);
    border-radius: var(--r);
    overflow: hidden;
  }
  .seg button,
  .chipbtn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border: 0;
    border-radius: 0;
    padding: 5px 10px;
    font-size: 12.5px;
    background: var(--panel);
    color: var(--mute);
  }
  .seg button + button {
    border-left: 1px solid var(--line);
  }
  .seg button span {
    font: 11px var(--font-mono);
    color: var(--faint);
  }
  .seg button[aria-pressed='true'],
  .chipbtn[aria-pressed='true'] {
    background: var(--accent-soft);
    color: var(--ink);
  }
  .chipbtn {
    border: 1px solid var(--line-strong);
    border-radius: var(--r);
  }
  .nomatch {
    margin-top: 12px;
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
  }
</style>
