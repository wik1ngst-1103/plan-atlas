<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { PlanSummary } from '../lib/generated/PlanSummary';
  import { t } from '../lib/i18n';
  import { activity } from '../lib/live';
  import { planStatus } from '../lib/plans';
  import { planSort, sortPlans, toggleSort, type PlanSortKey } from '../lib/planSort';
  import { projectColor } from '../lib/projectColor';
  import TopicChip from './TopicChip.svelte';

  /**
   * Plans as rows: title and badges, project (when mixed), state, progress, topics.
   * Built to stay readable at hundreds of plans; live work shows as a pulse, the dock has the detail.
   * Newest first by default; the column headers and the sort menu reorder (remembered per browser).
   * `limit` shows only the first rows of a fixed newest-first list, without sort controls.
   */
  let {
    plans,
    labels = {},
    showProject = false,
    limit = 0,
    toolbar,
  }: {
    plans: PlanSummary[];
    labels?: Record<string, string>;
    showProject?: boolean;
    limit?: number;
    toolbar?: Snippet;
  } = $props();

  const sortable = $derived(!limit);
  const rows = $derived(
    limit
      ? sortPlans(plans, { key: 'created', dir: 'desc' }).slice(0, limit)
      : sortPlans(plans, $planSort),
  );
  const SORTS = [
    ['created', 'desc'],
    ['created', 'asc'],
    ['title', 'asc'],
    ['title', 'desc'],
    ['status', 'asc'],
    ['progress', 'desc'],
    ['progress', 'asc'],
  ] as const;
  const sortValue = $derived(`${$planSort.key}:${$planSort.dir}`);
  function pick(v: string) {
    const [key, dir] = v.split(':') as [PlanSortKey, 'asc' | 'desc'];
    planSort.set({ key, dir });
  }
  const ariaSort = (key: PlanSortKey) =>
    $planSort.key === key ? ($planSort.dir === 'asc' ? 'ascending' : 'descending') : undefined;

  const live = $derived(new Set($activity.filter((a) => a.agents.length).map((a) => a.plan_id)));
  const stateOf = (p: PlanSummary) =>
    planStatus(
      p.done_count,
      p.task_count,
      live.has(p.id) || p.tasks.some((x) => x.status !== 'todo'),
    );
  const topics = (p: PlanSummary) => p.tags.filter((g) => !g.startsWith('type/'));
</script>

{#snippet head(key: PlanSortKey, label: string)}
  {#if sortable}
    <button
      class="sorter"
      class:on={$planSort.key === key}
      onclick={() => planSort.set(toggleSort($planSort, key))}
    >
      {label}<span class="arrow" aria-hidden="true">
        {$planSort.key === key ? ($planSort.dir === 'asc' ? '↑' : '↓') : '↕'}
      </span>
    </button>
  {:else}{label}{/if}
{/snippet}

{#if sortable}
  <div class="toolbar">
    {@render toolbar?.()}
    <label class="sortsel">
      <span>{$t('sort.label')}</span>
      <select value={sortValue} onchange={(e) => pick(e.currentTarget.value)}>
        {#each SORTS as [key, dir] (`${key}:${dir}`)}
          <option value="{key}:{dir}">{$t(`sort.${key}.${dir}`)}</option>
        {/each}
      </select>
    </label>
  </div>
{/if}

<div class="tbl" role="table">
  <div class="tr th" role="row">
    <span role="columnheader" aria-sort={sortable ? ariaSort('title') : undefined}>
      {@render head('title', $t('col.plan'))}
    </span>
    {#if showProject}<span role="columnheader" class="c-proj">{$t('col.project')}</span>{/if}
    <span role="columnheader" class="c-state" aria-sort={sortable ? ariaSort('status') : undefined}>
      {@render head('status', $t('col.status'))}
    </span>
    <span
      role="columnheader"
      class="c-prog"
      aria-sort={sortable ? ariaSort('progress') : undefined}
    >
      {@render head('progress', $t('col.progress'))}
    </span>
    <span role="columnheader" class="c-topics">{$t('col.topics')}</span>
  </div>
  {#each rows as p (p.id)}
    {@const st = stateOf(p)}
    <a
      class="tr"
      role="row"
      href="#/plan/{encodeURIComponent(p.id)}/docs"
      aria-label={$t('card.open', { title: p.title })}
    >
      <span class="c-title" role="cell">
        {#if live.has(p.id)}<span class="pulse" title={$t('live.planWorkingOne')}></span>{/if}
        <span class="title">{p.title}</span>
        {#if !p.structured}<span class="badge" title={$t('plan.importedHint')}>
            {$t('plan.imported')}
          </span>{/if}
        {#if p.fixes.length}
          <span class="badge fix" title={p.fixes.join(', ')}>{$t('label.fix')}</span>
        {:else if !p.feature}
          <span class="badge" title={$t('label.noSpecHint')}>{$t('label.noSpec')}</span>
        {/if}
        <span class="id">{p.id}</span>
      </span>
      {#if showProject}
        <span class="c-proj" role="cell">
          <span class="swatch" style="background:{$projectColor(p.project)}"></span>{p.project}
        </span>
      {/if}
      <span class="c-state" role="cell">
        {#if st}<span class="status st-{st}">{$t(`planStatus.${st}`)}</span>{:else}<span
            class="none"
          >
            {$t('plan.noTaskList')}
          </span>{/if}
      </span>
      <span class="c-prog" role="cell">
        {#if p.task_count}
          <span class="bar"><b style="width:{(p.done_count / p.task_count) * 100}%"></b></span>
          <span class="num">{p.done_count}/{p.task_count}</span>
        {/if}
      </span>
      <span class="c-topics" role="cell">
        {#each topics(p).slice(0, 1) as tag (tag)}<TopicChip {tag} label={labels[tag]} />{/each}
        {#if topics(p).length > 1}<span class="more">+{topics(p).length - 1}</span>{/if}
      </span>
    </a>
  {/each}
</div>

<style>
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    margin-bottom: 12px;
  }
  .sortsel {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    color: var(--mute);
  }
  .sorter {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    border: 0;
    background: none;
    padding: 0;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  .sorter:hover,
  .sorter.on {
    color: var(--ink);
  }
  .sorter .arrow {
    font-size: 11px;
    opacity: 0.5;
  }
  .sorter.on .arrow {
    opacity: 1;
  }
  .tbl {
    container-type: inline-size;
    border: 1px solid var(--line);
    border-radius: var(--r);
    background: var(--panel);
    overflow: hidden;
  }
  .tr {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 120px 150px minmax(0, 150px);
    align-items: center;
    gap: 16px;
    min-height: 44px;
    padding: 6px 16px;
    border-top: 1px solid var(--line);
    color: var(--ink);
  }
  .tbl:has(.c-proj) .tr {
    grid-template-columns: minmax(0, 1fr) 140px 120px 150px;
  }
  .tbl:has(.c-proj) .c-topics {
    display: none;
  }
  .th .c-proj {
    font-size: inherit;
    color: inherit;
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
  .c-title {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .title {
    flex: 0 1 auto;
    min-width: 96px;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
  .id {
    margin-left: auto;
    padding-left: 8px;
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: 11.5px var(--font-mono);
    color: var(--faint);
  }
  .pulse {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--run);
    box-shadow: 0 0 0 3px var(--run-soft);
  }
  .badge {
    flex: none;
  }
  .c-proj {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    color: var(--mute);
    font-size: 13px;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .swatch {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 2px;
  }
  .c-prog {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .c-prog .bar {
    flex: 1;
    margin: 0;
  }
  .num {
    font: 12px var(--font-mono);
    color: var(--mute);
    font-variant-numeric: tabular-nums;
    min-width: 40px;
    text-align: right;
  }
  .c-topics :global(> *:first-child) {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .c-topics {
    align-items: center;
    display: flex;
    gap: 4px;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
  }
  .more,
  .none {
    color: var(--faint);
    font-size: 12px;
  }
  @container (max-width: 860px) {
    .id {
      display: none;
    }
  }
  @container (max-width: 700px) {
    .tr,
    .tbl:has(.c-proj) .tr {
      grid-template-columns: minmax(0, 1fr) 120px 140px;
    }
    .c-topics,
    .c-proj {
      display: none;
    }
  }
  @container (max-width: 480px) {
    .tr,
    .tbl:has(.c-proj) .tr {
      grid-template-columns: minmax(0, 1fr) 96px;
    }
    .c-state {
      display: none;
    }
  }
</style>
