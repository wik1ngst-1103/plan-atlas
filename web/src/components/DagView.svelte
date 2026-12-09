<script lang="ts" module>
  import { writable } from 'svelte/store';
  import type { Orient } from '../lib/flowRoute';

  const KEY = 'plan-atlas.flowOrient';
  function initial(): Orient | 'auto' {
    try {
      const v = localStorage.getItem(KEY);
      return v === 'h' || v === 'v' ? v : 'auto';
    } catch {
      return 'auto';
    }
  }
  /** Diagram direction the reader picked (auto: left to right while it fits). */
  export const flowOrient = writable<Orient | 'auto'>(initial());
  flowOrient.subscribe((v) => {
    try {
      if (v === 'auto') localStorage.removeItem(KEY);
      else localStorage.setItem(KEY, v);
    } catch {
      /* not remembered */
    }
  });

  export type DagNode = {
    id: string;
    title: string;
    status: 'todo' | 'in_progress' | 'review' | 'done';
    statusLabel: string;
    /** Short mono text at the bottom right (e.g. "3/5"). */
    meta?: string;
    /** Complexity 1–5 as pips, instead of `meta`. */
    pips?: number | null;
    running?: boolean;
  };
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';
  import StateMark, { type Mark } from './StateMark.svelte';
  import { lineage } from '../lib/flow';
  import { fitFlow, routeFlow } from '../lib/flowRoute';
  import { t } from '../lib/i18n';

  /**
   * A layered dependency diagram (tasks of a plan, or plans linked to each other).
   * Styled after the diagram-design rules: flat boxes with hairline borders, muted
   * orthogonal connectors with rounded elbows, the accent kept for the critical path.
   * It fits the width it is given — left to right while boxes stay readable, else top
   * to bottom — so it reads by scrolling the page, not a horizontal scrollbar.
   */
  let {
    deps,
    nodes,
    dotted = new Set<string>(),
    waveLabel = null,
    label,
    onopen,
    legend,
    controls = true,
    showCritical = true,
  }: {
    /** Each item and the items it comes after. */
    deps: { id: string; depends_on: string[] }[];
    nodes: DagNode[];
    /** `from>to` keys drawn dotted (a looser link than "needs"). */
    dotted?: Set<string>;
    waveLabel?: ((n: number) => string) | null;
    label: string;
    onopen: (id: string) => void;
    legend?: Snippet;
    /** The direction switch (shown once when several diagrams share a page). */
    controls?: boolean;
    /** Accent the longest chain (meaningful for tasks, not for linked plans). */
    showCritical?: boolean;
  } = $props();

  const ICON: Record<DagNode['status'], Mark> = {
    todo: 'empty',
    in_progress: 'half',
    review: 'most',
    done: 'full',
  };
  const byId = $derived(new Map(nodes.map((n) => [n.id, n])));

  let avail = $state(0);
  const fit = $derived(fitFlow(deps, avail || 1000, $flowOrient));
  const layout = $derived(fit.layout);
  const geo = $derived(routeFlow(layout, fit.orient, fit.boxW));
  /** Slightly too wide: shrink to fit rather than scroll, down to a still-readable size. */
  const MIN_SCALE = 0.72;
  const scale = $derived(avail ? Math.max(MIN_SCALE, Math.min(1, (avail - 2) / geo.width)) : 1);
  const W = $derived(geo.boxW);
  const H = $derived(geo.boxH);
  const critical = $derived(
    new Set(showCritical ? layout.nodes.filter((n) => n.critical).map((n) => n.id) : []),
  );

  let hovered = $state<string | null>(null);
  const lit = $derived(hovered ? lineage(layout, hovered) : null);

  const maxChars = $derived(Math.max(12, Math.floor((W - 24) / 7.2)));
  const short = (s: string) => (s.length > maxChars ? `${s.slice(0, maxChars - 1)}…` : s);
  const onKey = (e: KeyboardEvent, id: string) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      onopen(id);
    }
  };

  // Too wide even at the smallest box: drag the background to pan.
  let scroller = $state<HTMLDivElement>();
  let pan: { x: number; left: number } | null = null;
  const overflow = $derived(avail > 0 && geo.width * scale > avail);
  $effect(() => {
    const el = scroller;
    if (!el) return;
    avail = el.clientWidth;
    // Not in every environment (tests): then the diagram keeps its natural size.
    if (typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => (avail = el.clientWidth));
    ro.observe(el);
    return () => ro.disconnect();
  });
  function down(e: PointerEvent) {
    if (!overflow || e.button !== 0 || (e.target as Element).closest('.node')) return;
    pan = { x: e.clientX, left: scroller!.scrollLeft };
    scroller!.setPointerCapture?.(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!pan) return;
    scroller!.scrollLeft = pan.left - (e.clientX - pan.x);
  }
</script>

<div class="bar-top">
  <div class="legend">{@render legend?.()}</div>
  {#if controls}<div class="seg" role="group" aria-label={$t('flow.direction')}>
      {#each ['auto', 'h', 'v'] as const as o (o)}
        <button aria-pressed={$flowOrient === o} onclick={() => flowOrient.set(o)}>
          {$t(`flow.orient.${o}`)}
        </button>
      {/each}
    </div>{/if}
</div>

<div
  class="dag"
  class:pannable={overflow}
  bind:this={scroller}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={() => (pan = null)}
  onpointercancel={() => (pan = null)}
  role="presentation"
>
  <svg
    width={geo.width * scale}
    height={geo.height * scale}
    viewBox="0 0 {geo.width} {geo.height}"
    role="group"
    aria-label={label}
  >
    <defs>
      {#each ['n', 'c', 'w'] as k (k)}
        <marker
          id="dag-arrow-{k}"
          viewBox="0 0 10 12"
          refX="9"
          refY="6"
          markerUnits="userSpaceOnUse"
          markerWidth="10"
          markerHeight="12"
          orient="auto"
        >
          <path d="M1,1 L9,6 L1,11" class="arrow arrow-{k}" />
        </marker>
      {/each}
    </defs>
    {#if waveLabel}
      {#each geo.groups as g (g.n)}
        {#if g.n % 2 === 0}<rect
            class="band"
            x={g.band.x}
            y={g.band.y}
            width={g.band.w}
            height={g.band.h}
            rx="6"
          />{/if}
        <text class="wave" x={g.label.x} y={g.label.y}>{waveLabel(g.n)}</text>
      {/each}
    {/if}
    {#each geo.edges as r (`${r.edge.from}>${r.edge.to}`)}
      {@const e = r.edge}
      <path
        class="edge"
        class:critical={showCritical && e.critical}
        class:broken={e.broken}
        class:dotted={dotted.has(`${e.from}>${e.to}`)}
        class:dim={lit && !(lit.has(e.from) && lit.has(e.to))}
        d={r.d}
        marker-end="url(#dag-arrow-{e.broken ? 'w' : showCritical && e.critical ? 'c' : 'n'})"
      />
    {/each}
    {#each layout.nodes as n (n.id)}
      {@const node = byId.get(n.id)}
      {@const p = geo.nodes.get(n.id)!}
      {#if node}
        <g
          class="node st-{node.status}"
          class:critical={critical.has(n.id)}
          class:running={node.running}
          class:dim={lit && !lit.has(n.id)}
          data-id={n.id}
          role="button"
          tabindex="0"
          aria-label="{n.id} · {node.title} · {node.statusLabel}"
          transform="translate({p.x},{p.y})"
          onclick={() => onopen(n.id)}
          onkeydown={(e) => onKey(e, n.id)}
          onmouseenter={() => (hovered = n.id)}
          onmouseleave={() => (hovered = null)}
          onfocus={() => (hovered = n.id)}
          onblur={() => (hovered = null)}
        >
          <title>{n.id} · {node.title}</title>
          <rect class="box" width={W} height={H} rx="6" />
          <text class="tid" x="12" y="19">{n.id}</text>
          <text class="tname" x="12" y="37">{short(node.title)}</text>
          <g class="smk"><StateMark mark={ICON[node.status]} size={10} x={12} y={45} /></g>
          <text class="tstat" x="27" y="54">{node.statusLabel}</text>
          {#if node.pips}
            {#each [1, 2, 3, 4, 5] as k (k)}
              <rect
                class="pip"
                class:f={k <= (node.pips ?? 0)}
                x={W - 12 - (6 - k) * 7}
                y="47"
                width="4"
                height="8"
                rx="1"
              />
            {/each}
          {:else if node.meta}
            <text class="meta" x={W - 12} y="54">{node.meta}</text>
          {/if}
        </g>
      {/if}
    {/each}
  </svg>
</div>

<style>
  .bar-top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    margin: 0 0 12px;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
    font-size: 12px;
    color: var(--mute);
  }
  .seg {
    display: inline-flex;
    border: 1px solid var(--line-strong);
    border-radius: var(--r);
    overflow: hidden;
  }
  .seg button {
    border: 0;
    border-radius: 0;
    padding: 3px 10px;
    font-size: 12px;
    background: var(--panel);
    color: var(--mute);
  }
  .seg button + button {
    border-left: 1px solid var(--line);
  }
  .seg button[aria-pressed='true'] {
    background: var(--accent-soft);
    color: var(--ink);
  }
  .dag {
    overflow-x: auto;
    overflow-y: hidden;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--panel);
  }
  .dag.pannable {
    cursor: grab;
  }
  svg {
    display: block;
    margin: 0 auto;
    font-family: var(--font-sans, inherit);
  }
  .band {
    fill: var(--bg);
  }
  .wave {
    font: 500 11px var(--font-mono);
    letter-spacing: 0.04em;
    text-transform: uppercase;
    fill: var(--faint);
  }
  .edge {
    fill: none;
    stroke: var(--mute);
    stroke-opacity: 0.55;
    stroke-width: 1.25;
    transition: opacity 0.15s;
  }
  .edge.dotted {
    stroke-dasharray: 2 4;
  }
  .edge.critical {
    stroke: var(--accent);
    stroke-opacity: 1;
    stroke-width: 2;
  }
  .edge.broken {
    stroke: var(--warn);
    stroke-opacity: 1;
    stroke-dasharray: 5 4;
  }
  .arrow {
    fill: none;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .arrow-n {
    stroke: var(--mute);
  }
  .arrow-c {
    stroke: var(--accent);
  }
  .arrow-w {
    stroke: var(--warn);
  }
  .node {
    cursor: pointer;
    outline: none;
    transition: opacity 0.15s;
  }
  .box {
    fill: var(--panel);
    stroke: var(--line-strong);
    stroke-width: 1;
  }
  .node.critical .box {
    stroke: var(--ink);
    stroke-opacity: 0.7;
    stroke-width: 1.5;
  }
  .node.st-in_progress .box {
    fill: var(--run-soft);
    stroke: var(--run);
  }
  .node.st-review .box {
    fill: var(--warn-soft);
    stroke: var(--warn);
  }
  .node:hover .box,
  .node:focus-visible .box {
    stroke: var(--accent);
    stroke-opacity: 1;
    stroke-width: 2;
  }
  .tid,
  .meta {
    font: 500 11px var(--font-mono);
    fill: var(--faint);
  }
  .meta {
    text-anchor: end;
  }
  .tname {
    font-size: 13px;
    font-weight: 600;
    fill: var(--ink);
  }
  .node.st-done .tname {
    fill: var(--mute);
  }
  .tstat {
    font-size: 11px;
    fill: var(--mute);
  }
  .smk {
    color: var(--mute);
  }
  .node.st-done .smk {
    color: var(--ok);
  }
  .node.st-in_progress .smk {
    color: var(--run);
  }
  .pip {
    fill: var(--line);
  }
  .pip.f {
    fill: var(--mute);
  }
  .dim {
    opacity: 0.25;
  }
  .running .box {
    animation: pulse 1.6s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      stroke-opacity: 0.35;
      opacity: 0.85;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .running .box {
      animation: none;
    }
  }
</style>
