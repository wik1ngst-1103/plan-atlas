<script lang="ts">
  import DagView from './DagView.svelte';
  import StateMark, { type Mark } from './StateMark.svelte';
  import { drawer } from '../lib/drawer';
  import { layoutFlow, type FlowWarning } from '../lib/flow';
  import type { Task } from '../lib/generated/Task';
  import type { TaskStatus } from '../lib/generated/TaskStatus';
  import { t } from '../lib/i18n';

  /**
   * A plan's tasks as a dependency diagram: one wave per column (or row, when the
   * diagram turns top to bottom to fit), tasks in a wave can run in parallel, arrows
   * from a dependency to the task that needs it, the longest chain in the accent.
   * Click (or Enter) opens the task drawer.
   */
  let {
    planId,
    tasks,
    running = new Set<string>(),
  }: { planId: string; tasks: Task[]; running?: Set<string> } = $props();

  const NAME_MAX = 26;
  const ICON: Record<TaskStatus, Mark> = {
    todo: 'empty',
    in_progress: 'half',
    review: 'most',
    done: 'full',
  };

  const layout = $derived(layoutFlow(tasks));
  const byId = $derived(new Map(tasks.map((x) => [x.id, x])));
  const nodes = $derived(
    tasks.map((x) => ({
      id: x.id,
      title: x.name,
      status: x.status,
      statusLabel: $t(`status.${x.status}`),
      pips: x.complexity,
      running: running.has(x.id),
    })),
  );

  const short = (s: string) => (s.length > NAME_MAX ? `${s.slice(0, NAME_MAX - 1)}…` : s);
  const open = (id: string) => drawer.open({ type: 'task', plan: planId, task: id });
  const label = (id: string) => {
    const task = byId.get(id);
    return task ? `${id} · ${task.name} · ${$t(`status.${task.status}`)}` : id;
  };
  const warnText = (w: FlowWarning) =>
    $t(w.code === 'cycle' ? 'flow.warnCycle' : 'flow.warnUnknown', { task: w.task, dep: w.dep });
</script>

{#if layout.warnings.length}
  <div class="warnbox" role="note">
    <ul>
      {#each layout.warnings as w, i (i)}<li>{warnText(w)}</li>{/each}
    </ul>
  </div>
{/if}

{#if layout.waves}
  <DagView
    deps={tasks}
    {nodes}
    label={$t('flow.diagramLabel', { n: layout.nodes.length })}
    waveLabel={(n) => $t('flow.wave', { n })}
    onopen={open}
  >
    {#snippet legend()}
      <span><i class="lg-col"></i>{$t('flow.legendParallel')}</span>
      <span><i class="lg-crit"></i>{$t('flow.legendCritical')}</span>
    {/snippet}
  </DagView>
{/if}

{#if layout.independent.length}
  <div class="independent">
    <h4>{$t('flow.independent')}</h4>
    <div class="chips">
      {#each layout.independent as id (id)}
        {@const task = byId.get(id)!}
        <button
          class="ind st-{task.status}"
          class:running={running.has(id)}
          title="{id} · {task.name}"
          aria-label={label(id)}
          onclick={() => open(id)}
        >
          <b>{id}</b>
          <span>{short(task.name)}</span>
          <small><StateMark mark={ICON[task.status]} /> {$t(`status.${task.status}`)}</small>
        </button>
      {/each}
    </div>
  </div>
{/if}

<style>
  .warnbox {
    background: var(--warn-soft);
    border: 1px solid color-mix(in srgb, var(--warn) 35%, transparent);
    border-radius: var(--r-lg);
    padding: 10px 14px;
    margin-bottom: 16px;
    font-size: 13px;
  }
  .warnbox ul {
    margin: 0;
    padding-left: 18px;
  }
  .lg-col,
  .lg-crit {
    display: inline-block;
    vertical-align: middle;
    margin-right: 6px;
  }
  .lg-col {
    width: 10px;
    height: 14px;
    border: 1px solid var(--line);
    border-radius: 3px;
  }
  .lg-crit {
    width: 22px;
    height: 3px;
    background: var(--accent);
    border-radius: 2px;
  }
  .ind.running {
    animation: pulse 1.6s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      stroke-opacity: 0.35;
      opacity: 0.85;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .ind.running {
      animation: none;
    }
  }
  .independent {
    margin-top: 20px;
  }
  .independent h4 {
    font-size: 12px;
    font-weight: 600;
    font-weight: 500;
    color: var(--faint);
    margin: 0 0 8px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
  .ind {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    width: 210px;
    padding: 8px 12px;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--panel);
    color: var(--ink);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .ind:hover,
  .ind:focus-visible {
    border-color: var(--accent);
  }
  .ind b {
    font-size: 11px;
    color: var(--mute);
  }
  .ind span {
    font-size: 13px;
    font-weight: 600;
  }
  .ind small {
    font-size: 11px;
    color: var(--mute);
  }
  .ind.st-in_progress {
    background: var(--run-soft);
    border-color: var(--run);
  }
  .ind.st-review {
    background: var(--warn-soft);
    border-color: var(--warn);
  }
  .ind.st-done {
    background: var(--ok-soft);
    border-color: var(--ok);
  }
</style>
