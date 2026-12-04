<script lang="ts">
  import StateMark, { type Mark } from './StateMark.svelte';
  import { drawer } from '../lib/drawer';
  import { layoutFlow, lineage, type FlowEdge, type FlowWarning } from '../lib/flow';
  import type { Task } from '../lib/generated/Task';
  import type { TaskStatus } from '../lib/generated/TaskStatus';
  import { t } from '../lib/i18n';

  /**
   * A plan's tasks as a left-to-right dependency diagram: one column per wave
   * (tasks in a column can run in parallel), arrows from a dependency to the task
   * that needs it, the longest chain in bold. Click (or Enter) opens the task drawer.
   */
  let {
    planId,
    tasks,
    running = new Set<string>(),
  }: { planId: string; tasks: Task[]; running?: Set<string> } = $props();

  const W = 210;
  const H = 64;
  const GX = 80;
  const GY = 18;
  const PAD = 24;
  const HEAD = 28;
  const NAME_MAX = 26;
  const ICON: Record<TaskStatus, Mark> = { todo: 'empty', in_progress: 'half', review: 'most', done: 'full' };

  const layout = $derived(layoutFlow(tasks));
  const byId = $derived(new Map(tasks.map((x) => [x.id, x])));
  const rows = $derived(
    Math.max(
      0,
      ...layout.nodes.map((n) => n.row + 1),
      ...layout.edges.flatMap((e) => e.via.map((v) => v.row + 1)),
    ),
  );
  const slotX = (wave: number) => PAD + (wave - 1) * (W + GX);
  const slotY = (row: number) => PAD + HEAD + row * (H + GY);
  const width = $derived(PAD * 2 + layout.waves * W + Math.max(0, layout.waves - 1) * GX);
  const height = $derived(PAD * 2 + HEAD + rows * H + Math.max(0, rows - 1) * GY);
  const pos = $derived(
    new Map(layout.nodes.map((n) => [n.id, { x: slotX(n.wave), y: slotY(n.row) }])),
  );

  let hovered = $state<string | null>(null);
  const lit = $derived(hovered ? lineage(layout, hovered) : null);

  const short = (s: string) => (s.length > NAME_MAX ? `${s.slice(0, NAME_MAX - 1)}…` : s);
  const open = (id: string) => drawer.open({ type: 'task', plan: planId, task: id });
  const onKey = (e: KeyboardEvent, id: string) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      open(id);
    }
  };
  const label = (id: string) => {
    const task = byId.get(id);
    return task ? `${id} · ${task.name} · ${$t(`status.${task.status}`)}` : id;
  };
  const curve = (x1: number, y1: number, x2: number, y2: number) => {
    const mx = (x1 + x2) / 2;
    return ` C${mx},${y1} ${mx},${y2} ${x2},${y2}`;
  };
  const edgePath = (e: FlowEdge) => {
    const a = pos.get(e.from)!;
    const b = pos.get(e.to)!;
    const x1 = a.x + W;
    const y1 = a.y + H / 2;
    const x2 = b.x;
    const y2 = b.y + H / 2;
    if (x2 <= x1) {
      // A broken (cycle) edge may point backwards; bow it out so it stays visible.
      return `M${x1},${y1} C${x1 + GX / 2},${y1} ${x2 - GX / 2},${y2} ${x2},${y2}`;
    }
    // Through each reserved slot as a straight line, curving between columns.
    let d = `M${x1},${y1}`;
    let [x, y] = [x1, y1];
    for (const v of e.via) {
      const vy = slotY(v.row) + H / 2;
      d += curve(x, y, slotX(v.wave), vy) + ` L${slotX(v.wave) + W},${vy}`;
      [x, y] = [slotX(v.wave) + W, vy];
    }
    return d + curve(x, y, x2, y2);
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

<p class="legend">
  <span><i class="lg-col"></i>{$t('flow.legendParallel')}</span>
  <span><i class="lg-crit"></i>{$t('flow.legendCritical')}</span>
</p>

{#if layout.waves}
  <div class="flow">
    <svg {width} {height} viewBox="0 0 {width} {height}" role="group">
      <defs>
        <marker
          id="flow-arrow"
          viewBox="0 0 10 10"
          refX="9"
          refY="5"
          markerUnits="userSpaceOnUse"
          markerWidth="9"
          markerHeight="9"
          orient="auto-start-reverse"
        >
          <path d="M0,0 L10,5 L0,10 z" class="arrow" />
        </marker>
      </defs>
      {#each Array.from({ length: layout.waves }, (_, i) => i) as i (i)}
        <text class="wave" x={PAD + i * (W + GX)} y={PAD + 12}>
          {$t('flow.wave', { n: i + 1 })}
        </text>
      {/each}
      {#each layout.edges as e (`${e.from}>${e.to}`)}
        <path
          class="edge"
          class:critical={e.critical}
          class:broken={e.broken}
          class:dim={lit && !(lit.has(e.from) && lit.has(e.to))}
          d={edgePath(e)}
          marker-end="url(#flow-arrow)"
        />
      {/each}
      {#each layout.nodes as n (n.id)}
        {@const task = byId.get(n.id)!}
        {@const p = pos.get(n.id)!}
        <g
          class="node st-{task.status}"
          class:critical={n.critical}
          class:running={running.has(n.id)}
          class:dim={lit && !lit.has(n.id)}
          data-id={n.id}
          role="button"
          tabindex="0"
          aria-label={label(n.id)}
          transform="translate({p.x},{p.y})"
          onclick={() => open(n.id)}
          onkeydown={(e) => onKey(e, n.id)}
          onmouseenter={() => (hovered = n.id)}
          onmouseleave={() => (hovered = null)}
          onfocus={() => (hovered = n.id)}
          onblur={() => (hovered = null)}
        >
          <title>{n.id} · {task.name}</title>
          <rect class="box" width={W} height={H} rx="10" />
          <text class="tid" x="12" y="19">{n.id}</text>
          <text class="tname" x="12" y="37">{short(task.name)}</text>
          <g class="smk"><StateMark mark={ICON[task.status]} size={10} x={12} y={45} /></g>
          <text class="tstat" x="27" y="54">{$t(`status.${task.status}`)}</text>
          {#each [1, 2, 3, 4, 5] as k (k)}
            <rect
              class="pip"
              class:f={k <= (task.complexity ?? 0)}
              x={W - 12 - (6 - k) * 8}
              y="46"
              width="6"
              height="10"
              rx="2"
            />
          {/each}
        </g>
      {/each}
    </svg>
  </div>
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
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 18px;
    font-size: 12px;
    color: var(--mute);
    margin: 0 0 12px;
  }
  .legend span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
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
  .flow {
    overflow-x: auto;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--panel);
  }
  svg {
    display: block;
  }
  .wave {
    font-size: 11px;
    font-weight: 600;
    font-weight: 500;
    fill: var(--faint);
  }
  .edge {
    fill: none;
    stroke: var(--line);
    stroke-width: 1.6;
    transition: opacity 0.15s;
  }
  .edge.critical {
    stroke: var(--accent);
    stroke-width: 3;
  }
  .edge.broken {
    stroke: var(--warn);
    stroke-dasharray: 5 4;
  }
  .arrow {
    fill: var(--mute);
  }
  .node {
    cursor: pointer;
    outline: none;
    transition: opacity 0.15s;
  }
  .box {
    fill: var(--panel);
    stroke: var(--line);
    stroke-width: 1.2;
  }
  .node.st-in_progress .box {
    fill: var(--run-soft);
    stroke: var(--run);
  }
  .node.st-review .box {
    fill: var(--warn-soft);
    stroke: var(--warn);
  }
  .node.st-done .box {
    fill: var(--ok-soft);
    stroke: var(--ok);
  }
  .node.critical .box {
    stroke: var(--accent);
    stroke-width: 2.2;
  }
  .node:hover .box,
  .node:focus-visible .box {
    stroke: var(--accent);
    stroke-width: 2.5;
  }
  .tid {
    font-size: 11px;
    font-weight: 600;
    fill: var(--mute);
  }
  .tname {
    font-size: 13px;
    font-weight: 600;
    fill: var(--ink);
  }
  .tstat {
    font-size: 11px;
    fill: var(--mute);
  }
  .smk {
    color: var(--mute);
  }
  .pip {
    fill: var(--line);
  }
  .pip.f {
    fill: var(--warn);
  }
  .dim {
    opacity: 0.3;
  }
  .running .box,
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
    .running .box,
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
