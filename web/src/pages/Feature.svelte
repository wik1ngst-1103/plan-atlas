<script lang="ts">
  import BoardColumns from '../components/BoardColumns.svelte';
  import ChecklistView from '../components/ChecklistView.svelte';
  import CoverageView from '../components/CoverageView.svelte';
  import DocTree from '../components/DocTree.svelte';
  import DocView from '../components/DocView.svelte';
  import FeatureFlow from '../components/FeatureFlow.svelte';
  import FlowView from '../components/FlowView.svelte';
  import ResumeBanner from '../components/ResumeBanner.svelte';
  import SpecView from '../components/SpecView.svelte';
  import TrackBanner from '../components/TrackBanner.svelte';
  import { ApiError, api } from '../lib/api';
  import { drawer } from '../lib/drawer';
  import { featureNumber } from '../lib/featureText';
  import type { Feature } from '../lib/generated/Feature';
  import type { Plan } from '../lib/generated/Plan';
  import type { ResumeBrief } from '../lib/generated/ResumeBrief';
  import type { TaskRow as TaskItem } from '../lib/generated/TaskRow';
  import type { TaskStatus } from '../lib/generated/TaskStatus';
  import type { WorkDetail } from '../lib/generated/WorkDetail';
  import { t } from '../lib/i18n';
  import { activity } from '../lib/live';
  import { rememberPlan } from '../lib/planProject';
  import { uniqueAnchors } from '../lib/plans';
  import { onDataChange } from '../lib/refetch';
  import { route, type FeatureTab } from '../lib/router';
  import { toast } from '../lib/toast';

  const id = $derived($route.page === 'feature' ? $route.feature : '');
  const tab = $derived<FeatureTab>($route.page === 'feature' ? $route.tab : 'flow');
  const TABS: FeatureTab[] = ['flow', 'coverage', 'spec', 'plan', 'checklist', 'docs'];
  const enc = encodeURIComponent;

  let feature = $state<Feature | null>(null);
  let plan = $state<Plan | null>(null);
  let resume = $state<WorkDetail | null>(null);
  let error = $state<string | null>(null);
  let notFound = $state(false);

  async function load(featureId: string) {
    try {
      const r = await api.get<{ feature: Feature; plan: Plan | null }>(
        `/api/features/${enc(featureId)}`,
      );
      if (featureId !== id) return;
      feature = r.feature;
      plan = r.plan;
      rememberPlan(r.feature.meta.id, r.feature.meta.project, r.feature.meta.title);
      void loadResume(r.feature);
      error = null;
      notFound = false;
    } catch (e) {
      if (featureId !== id) return;
      if (e instanceof ApiError && e.status === 404) notFound = true;
      else error = (e as Error).message;
    }
  }

  /** The "Continue" strip: only while the feature is not converged (spec-lineage §8). */
  async function loadResume(f: Feature) {
    if (f.meta.status === 'converged') {
      resume = null;
      return;
    }
    const q = `project=${enc(f.meta.project)}&id=${enc(f.meta.id)}`;
    try {
      const r = await api.get<ResumeBrief>(`/api/resume?${q}`);
      if (f.meta.id === id) resume = r.selected;
    } catch {
      resume = null;
    }
  }

  $effect(() => {
    const featureId = id;
    feature = null;
    plan = null;
    resume = null;
    notFound = false;
    error = null;
    void load(featureId);
    return onDataChange(() => void load(featureId));
  });

  const meta = $derived(feature?.meta ?? null);
  const trackLabel = $derived.by(() => {
    if (!meta) return '';
    const steps = meta.track.proposed.length
      ? meta.track.proposed.map((s) => $t(`fstep.${s}`)).join(' · ')
      : $t('feature.trackCore');
    return $t(meta.track.confirmed ? 'feature.trackConfirmed' : 'feature.trackProposed', { steps });
  });
  const TAB_LABEL: Record<FeatureTab, string> = {
    flow: 'feature.tabFlow',
    coverage: 'feature.tabCoverage',
    spec: 'feature.tabSpec',
    plan: 'feature.tabPlan',
    checklist: 'feature.tabChecklist',
    docs: 'feature.tabDocs',
  };
  const tabLabel = (x: FeatureTab) => $t(TAB_LABEL[x]);

  // Plan tab: the plan's document, tasks and flow, shown with the existing views.
  type PlanView = 'doc' | 'tasks' | 'flow';
  let planView = $state<PlanView>('doc');
  const planSections = $derived(plan ? uniqueAnchors(plan.sections) : []);
  const running = $derived(
    new Set(
      $activity
        .filter((a) => plan && a.plan_id === plan.id && a.agents.length > 0)
        .map((a) => a.task_id),
    ),
  );
  const items = $derived<TaskItem[]>(
    plan
      ? plan.tasks.map((task) => ({
          plan_id: plan!.id,
          plan_title: plan!.title,
          project: plan!.project,
          plan_tags: plan!.tags,
          task,
        }))
      : [],
  );

  /** Coverage tab: the user confirms or revokes one requirement (spec §9.1). */
  async function confirmRequirement(reqId: string, confirmed: boolean) {
    if (!feature) return;
    try {
      const r = await api.patch<{ feature: Feature; plan: Plan | null }>(
        `/api/features/${enc(feature.meta.id)}/requirements/${enc(reqId)}`,
        { confirmed },
      );
      feature = r.feature;
      plan = r.plan;
    } catch (e) {
      toast($t('coverage.confirmFailed', { message: (e as Error).message }), { error: true });
    }
  }

  const openTask = (taskId: string) =>
    plan && drawer.open({ type: 'task', plan: plan.id, task: taskId });

  async function move(item: TaskItem, next: TaskStatus) {
    try {
      const updated = await api.patch<Plan>(
        `/api/plans/${enc(item.plan_id)}/tasks/${enc(item.task.id)}`,
        { status: next },
      );
      if (plan && updated.id === plan.id) plan = { ...plan, ...updated };
    } catch (e) {
      toast($t('fplan.moveFailed', { message: (e as Error).message }), { error: true });
    }
  }
</script>

<!-- The flow map needs the full width; the other tabs keep the reading width. -->
<div class="page" class:wide={tab === 'flow'}>
  {#if notFound}
    <div class="empty">
      {$t('feature.notFound')} <a href="#/home">{$t('feature.back')}</a>
    </div>
  {:else if error}
    <div class="empty">
      {$t('error.load', { message: error })}
      <button onclick={() => load(id)}>{$t('error.retry')}</button>
    </div>
  {:else if !feature || !meta}
    <p class="lead">{$t('common.loading')}</p>
  {:else}
    <header class="hero">
      <div class="kind">{$t('feature.kind', { n: featureNumber(meta.feature) })}</div>
      <h1 class="page-title">
        {meta.title}
        {#if meta.kind === 'small'}<span class="badge">{$t('label.small')}</span>{/if}
      </h1>
      <div class="facts">
        <span class="status st-{meta.status}">{$t(`feature.status.${meta.status}`)}</span>
        <span>{trackLabel}</span>
      </div>
    </header>

    {#if resume && meta.status !== 'converged'}<ResumeBanner detail={resume} />{/if}

    <nav class="subtabs" aria-label={$t('feature.kind', { n: featureNumber(meta.feature) })}>
      {#each TABS as x (x)}
        <a class:on={tab === x} href="#/feature/{enc(meta.id)}/{x}">{tabLabel(x)}</a>
      {/each}
    </nav>

    {#if tab === 'coverage'}
      <CoverageView {feature} {plan} onConfirm={confirmRequirement} onOpenTask={openTask} />
    {:else if tab === 'spec'}
      <SpecView spec={feature.spec} />
    {:else if tab === 'plan'}
      {#if !plan}
        <div class="empty tabbody">{$t('fplan.none')}</div>
      {:else}
        <div class="planviews tabbody">
          <button class:on={planView === 'doc'} onclick={() => (planView = 'doc')}>
            {$t('plan.tabDocs')}
          </button>
          <button class:on={planView === 'tasks'} onclick={() => (planView = 'tasks')}>
            {$t('plan.tabTasks')} ({plan.tasks.length})
          </button>
          <button class:on={planView === 'flow'} onclick={() => (planView = 'flow')}>
            {$t('plan.tabFlow')}
          </button>
        </div>
        {#if planView === 'tasks'}
          {#if plan.tasks.length}
            <BoardColumns {items} onMove={move} />
          {:else}
            <div class="empty">{$t('plan.noTasks')}</div>
          {/if}
        {:else if planView === 'flow'}
          {#if plan.tasks.length}
            <FlowView planId={plan.id} tasks={plan.tasks} {running} />
          {:else}
            <div class="empty">{$t('plan.noTasks')}</div>
          {/if}
        {:else}
          <DocView planId={plan.id} sections={planSections} tasks={plan.tasks} />
        {/if}
      {/if}
    {:else if tab === 'checklist'}
      <ChecklistView
        featureId={meta.id}
        checklists={feature.checklists}
        onUpdate={(f) => (feature = f)}
      />
    {:else if tab === 'docs'}
      <DocTree featureId={meta.id} docs={feature.docs} />
    {:else}
      {#if !meta.track.confirmed}
        <TrackBanner {feature} onConfirmed={(f) => (feature = f)} />
      {/if}
      <FeatureFlow {feature} {plan} />
    {/if}
  {/if}
</div>

<style>
  .page.wide {
    max-width: none;
  }
  .hero {
    max-width: 860px;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 18px;
    color: var(--mute);
    font-size: 13.5px;
  }
  .subtabs {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    max-width: 1010px;
    border-bottom: 1px solid var(--line);
    margin: 22px 0 0;
  }
  .subtabs a {
    padding: 9px 14px;
    color: var(--mute);
    border-bottom: 2px solid transparent;
    font-weight: 500;
  }
  .subtabs a:hover {
    text-decoration: none;
    color: var(--ink);
  }
  .subtabs a.on {
    color: var(--accent);
    border-color: var(--accent);
  }
  .tabbody {
    margin-top: 20px;
  }
  .planviews {
    display: flex;
    gap: 6px;
    margin-bottom: 18px;
  }
  .planviews button.on {
    color: var(--accent);
    border-color: var(--accent);
    font-weight: 600;
  }
</style>
