<script lang="ts">
  import type { PlanSummary } from '../lib/generated/PlanSummary';
  import { t } from '../lib/i18n';
  import { activity } from '../lib/live';
  import { planStatus } from '../lib/plans';
  import { projectColor } from '../lib/projectColor';
  import TopicChip from './TopicChip.svelte';

  /**
   * Plans as rows: title and badges, project (when mixed), state, progress, topics.
   * Built to stay readable at hundreds of plans; live work shows as a pulse, the dock has the detail.
   */
  let {
    plans,
    labels = {},
    showProject = false,
  }: { plans: PlanSummary[]; labels?: Record<string, string>; showProject?: boolean } = $props();

  const live = $derived(new Set($activity.filter((a) => a.agents.length).map((a) => a.plan_id)));
  const stateOf = (p: PlanSummary) =>
    planStatus(p.done_count, p.task_count, live.has(p.id) || p.tasks.some((x) => x.status !== 'todo'));
  const topics = (p: PlanSummary) => p.tags.filter((g) => !g.startsWith('type/'));
</script>

<div class="tbl" role="table">
  <div class="tr th" role="row">
    <span role="columnheader">{$t('col.plan')}</span>
    {#if showProject}<span role="columnheader" class="c-proj">{$t('col.project')}</span>{/if}
    <span role="columnheader" class="c-state">{$t('col.status')}</span>
    <span role="columnheader" class="c-prog">{$t('col.progress')}</span>
    <span role="columnheader" class="c-topics">{$t('col.topics')}</span>
  </div>
  {#each plans as p (p.id)}
    {@const st = stateOf(p)}
    <a class="tr" role="row" href="#/plan/{encodeURIComponent(p.id)}/docs" aria-label={$t('card.open', { title: p.title })}>
      <span class="c-title" role="cell">
        {#if live.has(p.id)}<span class="pulse" title={$t('live.planWorkingOne')}></span>{/if}
        <span class="title">{p.title}</span>
        {#if !p.structured}<span class="badge" title={$t('plan.importedHint')}>{$t('plan.imported')}</span>{/if}
        {#if p.fixes.length}
          <span class="badge fix" title={p.fixes.join(', ')}>{$t('label.fix')}</span>
        {:else if !p.feature}
          <span class="badge" title={$t('label.noSpecHint')}>{$t('label.noSpec')}</span>
        {/if}
        <span class="id">{p.id}</span>
      </span>
      {#if showProject}
        <span class="c-proj" role="cell"><span class="swatch" style="background:{$projectColor(p.project)}"></span>{p.project}</span>
      {/if}
      <span class="c-state" role="cell">
        {#if st}<span class="status st-{st}">{$t(`planStatus.${st}`)}</span>{:else}<span class="none">{$t('plan.noTaskList')}</span>{/if}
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
