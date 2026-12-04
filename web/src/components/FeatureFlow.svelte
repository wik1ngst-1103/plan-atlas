<script lang="ts">
  import StateMark, { type Mark } from './StateMark.svelte';
  import { drawer } from '../lib/drawer';
  import { buildFlow, relatedTo, type FlowColumn } from '../lib/featureFlow';
  import type { Feature } from '../lib/generated/Feature';
  import type { FeatureStep } from '../lib/generated/FeatureStep';
  import type { Plan } from '../lib/generated/Plan';
  import type { StepState } from '../lib/generated/StepState';
  import type { Task } from '../lib/generated/Task';
  import type { FeatureTab } from '../lib/router';
  import { highlightedRequirement, highlightRequirement } from '../lib/highlight';
  import { t } from '../lib/i18n';

  /**
   * The feature's workflow as a left-to-right map: one box per step (✓ done, ● in progress,
   * ○ not started, ◌ skipped), the current step called out, and under each box the documents
   * that step produced. Docs written for a task hang under that task in Implement. Clicking a
   * requirement chip highlights the tasks covering it and dims everything else.
   */
  let { feature, plan }: { feature: Feature; plan: Plan | null } = $props();

  const W = 156; // box width = column width
  const GAP = 32;
  const PAD = 16;
  const TOP = 30; // room for the "Current" pill and skip arcs
  const BH = 78;
  const BOT = 34; // room for the converge → implement loop
  const FLAG_MAX = 22;
  const ICON: Record<StepState, Mark> = { done: 'check', active: 'half', todo: 'empty', skipped: 'skip' };
  const TAB: Record<FeatureStep, FeatureTab> = {
    specify: 'spec',
    clarify: 'spec',
    plan: 'plan',
    checklist: 'checklist',
    tasks: 'plan',
    analyze: 'docs',
    implement: 'plan',
    converge: 'plan',
  };

  const cols = $derived(buildFlow(feature, plan));
  const current = $derived(feature.derived.current);
  const enc = encodeURIComponent;
  const base = $derived(`#/feature/${enc(feature.meta.id)}`);
  const tasks = $derived(new Map((plan?.tasks ?? []).map((x) => [x.id, x])));
  const rounds = $derived(feature.meta.converge);
  const loop = $derived(rounds.length > 0 && rounds[rounds.length - 1].gaps > 0);

  const width = PAD * 2 + 8 * W + 7 * GAP;
  const height = TOP + BH + BOT;
  const x = (i: number) => PAD + i * (W + GAP);
  const mid = TOP + BH / 2;

  // Requirement highlight (shared with the Spec tab).
  // Only a requirement of this feature (the store outlives the page).
  const hl = $derived(
    feature.spec.requirements.some((r) => r.id === $highlightedRequirement)
      ? $highlightedRequirement
      : null,
  );
  const rel = $derived(hl ? relatedTo(hl, feature, plan) : null);
  // Requirements no task covers, as derived by the server (spec §9.2).
  const untasked = $derived(
    new Set(
      feature.derived.coverage.requirements.filter((r) => r.state === 'uncovered').map((r) => r.id),
    ),
  );
  const litSteps = $derived(
    new Set<FeatureStep>(
      rel ? ['specify', ...(rel.tasks.length ? (['tasks', 'implement'] as const) : [])] : [],
    ),
  );
  const dimTask = (id: string) => !!rel && !rel.tasks.includes(id);
  const dimDoc = (path: string) => !!rel && !rel.docs.includes(path);
  const toggleReq = (id: string) =>
    hl === id ? highlightedRequirement.set(null) : highlightRequirement(id);

  const stepName = (s: FeatureStep) => $t(`fstep.${s}`);
  const reasonOf = (c: FlowColumn) => c.view.reason ?? $t('fflow.notInTrack');
  const short = (s: string, n: number) => (s.length > n ? `${s.slice(0, n - 1)}…` : s);

  /** Small count shown next to the state: checklists done, tasks done, converge rounds. */
  function count(c: FlowColumn): string {
    if (c.step === 'checklist') {
      const lists = c.artifacts.flatMap((a) => (a.kind === 'checklist' ? [a] : []));
      return lists.length
        ? `${lists.filter((a) => a.checked === a.total).length}/${lists.length}`
        : '';
    }
    if (c.step === 'implement') {
      const s = c.artifacts.find((a) => a.kind === 'tasks');
      return s && s.kind === 'tasks' ? `${s.done}/${s.total}` : '';
    }
    if (c.step === 'converge') return rounds.length ? `↺${rounds.length}` : '';
    return '';
  }

  function label(c: FlowColumn): string {
    const parts = [stepName(c.step), $t(`fflow.state.${c.view.state}`)];
    const n = count(c);
    if (n) parts.push(n);
    if (c.step === current) parts.push($t('fflow.current'));
    if (c.view.state === 'skipped') parts.push($t('fflow.skippedWhy', { reason: reasonOf(c) }));
    for (const f of c.view.flags) parts.push($t(`fflag.${f}`));
    return parts.join(' · ');
  }

  const go = (tab: FeatureTab) => (location.hash = `${base}/${tab}`);
  const onKey = (e: KeyboardEvent, step: FeatureStep) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      go(TAB[step]);
    }
  };
  function openDoc(path: string) {
    if (path === 'spec.md') go('spec');
    else if (path === 'plan.md') go('plan');
    else drawer.open({ type: 'doc', feature: feature.meta.id, path });
  }
  const openTask = (id: string) => plan && drawer.open({ type: 'task', plan: plan.id, task: id });

  /** Arrows of the actual path: consecutive enabled steps; skipped ones are jumped over. */
  const hops = $derived.by(() => {
    const on = cols.map((c, i) => (c.view.state === 'skipped' ? -1 : i)).filter((i) => i >= 0);
    return on.slice(1).map((b, k) => ({ a: on[k], b }));
  });
  const hopPath = (a: number, b: number) => {
    if (b === a + 1) return `M${x(a) + W},${mid} L${x(b) - 2},${mid}`;
    const x1 = x(a) + W;
    const x2 = x(b);
    return `M${x1},${TOP + 14} C${x1 + GAP},${TOP - 26} ${x2 - GAP},${TOP - 26} ${x2 - 2},${TOP + 14}`;
  };
  const loopPath = () => {
    const from = x(7) + W / 2;
    const to = x(6) + W / 2;
    const y = TOP + BH;
    return `M${from},${y} C${from},${y + BOT} ${to},${y + BOT} ${to},${y + 3}`;
  };

  /** Implement column: active tasks first, then any task that has docs, each with its docs. */
  const groups = $derived.by(() => {
    const impl = cols[6].artifacts;
    const summary = impl.find((a) => a.kind === 'tasks');
    const ids: string[] = summary && summary.kind === 'tasks' ? [...summary.active] : [];
    const docs = new Map<string, { path: string; title: string }[]>();
    for (const a of impl) {
      if (a.kind !== 'doc' || !a.task) continue;
      if (!docs.has(a.task)) docs.set(a.task, []);
      docs.get(a.task)!.push({ path: a.path, title: a.title });
      if (!ids.includes(a.task)) ids.push(a.task);
    }
    return ids.map((id) => ({
      id,
      task: tasks.get(id) as Task | undefined,
      docs: docs.get(id) ?? [],
    }));
  });
  /** Nothing to list under the box (implement lists task groups, not its summary). */
  const isEmpty = (c: FlowColumn) =>
    c.step === 'implement'
      ? !groups.length
      : !c.artifacts.length && !(c.step === 'clarify' && feature.spec.needs_clarification);
  const range = (ids: string[]) =>
    ids.length > 1 ? `${ids[0]}…${ids[ids.length - 1]}` : (ids[0] ?? '');
</script>

<div class="fflow">
  <div class="head">
    <p class="legend" aria-hidden="true">
      <span><StateMark mark="check" /> {$t('fflow.state.done')}</span>
      <span><StateMark mark="half" /> {$t('fflow.state.active')}</span>
      <span><StateMark mark="empty" /> {$t('fflow.state.todo')}</span>
      <span class="sk"><StateMark mark="skip" /> {$t('fflow.state.skipped')}</span>
    </p>
    <span class="now">
      {#if current}
        <i></i>{$t('fflow.currentStep', { step: stepName(current) })}
      {:else}
        {$t('feature.stepDone')}
      {/if}
    </span>
  </div>

  {#if hl && rel}
    <div class="hlbar" role="status">
      <span>
        {rel.tasks.length
          ? $t('fflow.coveredBy', { id: hl, tasks: rel.tasks.join(', ') })
          : $t('fflow.uncovered', { id: hl })}
      </span>
      <button onclick={() => highlightedRequirement.set(null)}>{$t('fflow.clear')}</button>
    </div>
  {/if}

  <div class="scroll">
    <div class="canvas" style="width:{width}px">
      <svg
        {width}
        {height}
        viewBox="0 0 {width} {height}"
        role="group"
        aria-label={$t('fflow.map')}
      >
        <defs>
          <marker
            id="fflow-arrow"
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

        <!-- Faint rail through every step, including skipped ones. -->
        {#each cols.slice(1) as _, i (i)}
          <line class="rail" x1={x(i) + W} y1={mid} x2={x(i + 1)} y2={mid} />
        {/each}
        {#each hops as h (`${h.a}>${h.b}`)}
          <path
            class="hop"
            class:dim={rel && !(litSteps.has(cols[h.a].step) && litSteps.has(cols[h.b].step))}
            d={hopPath(h.a, h.b)}
            marker-end="url(#fflow-arrow)"
          />
        {/each}
        {#if loop}
          <path class="loop" class:dim={rel} d={loopPath()} marker-end="url(#fflow-arrow)">
            <title>{$t('fflow.loop', { n: rounds.length })}</title>
          </path>
          <text class="looptxt" x={(x(6) + x(7) + W) / 2} y={TOP + BH + BOT - 4}>
            ↺{rounds.length}
          </text>
        {/if}

        {#each cols as c, i (c.step)}
          {@const isCur = c.step === current}
          {@const n = count(c)}
          <g
            class="node st-{c.view.state}"
            class:current={isCur}
            class:skipped={c.view.state === 'skipped'}
            class:dim={rel && !litSteps.has(c.step)}
            data-step={c.step}
            role="button"
            tabindex="0"
            aria-label={label(c)}
            transform="translate({x(i)},{TOP})"
            onclick={() => go(TAB[c.step])}
            onkeydown={(e) => onKey(e, c.step)}
          >
            <title>{label(c)}</title>
            {#if isCur}
              <rect class="halo" x="-4" y="-4" width={W + 8} height={BH + 8} rx="13" />
            {/if}
            <rect class="box" width={W} height={BH} rx="10" />
            <g class="smk"><StateMark mark={ICON[c.view.state]} size={11} x={12} y={14} /></g>
            <text class="sname" x="29" y="24">
              {short(stepName(c.step), 16)}
            </text>
            <text class="sstate" x="12" y="44">
              {$t(`fflow.state.${c.view.state}`)}{n ? ` · ${n}` : ''}
            </text>
            {#if c.view.flags.length}
              <g class="flag" transform="translate(8,54)">
                <rect width={W - 16} height="17" rx="8.5" />
                <text x="8" y="12.5">
                  ⚠ {short($t(`fflag.${c.view.flags[0]}`), FLAG_MAX)}{c.view.flags.length > 1
                    ? ` +${c.view.flags.length - 1}`
                    : ''}
                </text>
              </g>
            {/if}
            {#if isCur}
              <g class="pill" transform="translate({W / 2 - 40},-26)">
                <rect width="80" height="18" rx="9" />
                <text x="40" y="12.8">{$t('fflow.current')}</text>
              </g>
            {/if}
          </g>
        {/each}
      </svg>

      <div
        class="cols"
        style="padding:0 {PAD}px;grid-template-columns:repeat(8,{W}px);column-gap:{GAP}px"
      >
        {#each cols as c (c.step)}
          <div class="col" class:skipped={c.view.state === 'skipped'} data-col={c.step}>
            {#if c.view.state === 'skipped'}
              <p class="why">{$t('fflow.skippedWhy', { reason: reasonOf(c) })}</p>
            {/if}
            {#if isEmpty(c)}
              {#if c.view.state !== 'skipped'}<p class="none">{$t('fflow.nothing')}</p>{/if}
            {:else}
              <ul class="arts">
                {#if c.step === 'clarify' && feature.spec.needs_clarification}
                  <li class="warnline">
                    ⚠ {$t('fflow.openQuestions', { n: feature.spec.needs_clarification })}
                  </li>
                {/if}
                {#each c.artifacts as a, k (k)}
                  {#if a.kind === 'spec'}
                    <li>
                      <button class="doc" class:dim={rel} onclick={() => openDoc('spec.md')}>
                        spec.md
                      </button>
                      {#if a.stories.length}
                        <div class="stories" class:dim={rel}>
                          {#each a.stories as s (s)}<code>{s}</code>{/each}
                        </div>
                      {/if}
                      {#if a.reqs.length}
                        <div class="reqs">
                          {#each a.reqs as r (r)}
                            <button
                              class="req"
                              class:on={hl === r}
                              class:dim={hl && hl !== r}
                              class:untasked={untasked.has(r)}
                              data-req={r}
                              aria-pressed={hl === r}
                              title={$t('fflow.reqHighlight', { id: r })}
                              onclick={() => toggleReq(r)}
                            >
                              {r}{#if untasked.has(r)}<small>{$t('fflow.noTask')}</small>{/if}
                            </button>
                          {/each}
                        </div>
                      {/if}
                    </li>
                  {:else if a.kind === 'doc' && !a.task}
                    <li>
                      <button
                        class="doc"
                        class:dim={dimDoc(a.path)}
                        data-doc={a.path}
                        title={a.title}
                        onclick={() => openDoc(a.path)}
                      >
                        {a.path === 'spec.md' ? `spec.md · ${a.title}` : a.path}
                      </button>
                    </li>
                  {:else if a.kind === 'checklist'}
                    <li>
                      <a
                        class="doc chk"
                        class:complete={a.checked === a.total}
                        class:dim={rel}
                        href="{base}/checklist"
                      >
                        {a.domain}.md <small>{a.checked}/{a.total}</small>
                      </a>
                    </li>
                  {:else if a.kind === 'tasks' && c.step === 'tasks'}
                    <li>
                      <div class="sum" class:dim={rel}>
                        {range(plan?.tasks.map((x) => x.id) ?? [])}
                        <small>{$t('fflow.tasksDone', { done: a.done, total: a.total })}</small>
                      </div>
                      <div class="chips">
                        {#each plan?.tasks ?? [] as tk (tk.id)}
                          <button
                            class="tchip st-{tk.status}"
                            class:dim={dimTask(tk.id)}
                            data-task={tk.id}
                            title="{tk.id} · {tk.name} · {$t(`status.${tk.status}`)}"
                            onclick={() => openTask(tk.id)}
                          >
                            {tk.id.replace(/^TASK-/, '')}
                          </button>
                        {/each}
                      </div>
                    </li>
                  {:else if a.kind === 'rounds'}
                    {#each a.rounds as r (r.round)}
                      <li class="round" class:dim={rel} class:clean={r.gaps === 0}>
                        {$t('fflow.round', { n: r.round, gaps: r.gaps, unverified: r.unverified })}
                      </li>
                    {/each}
                  {/if}
                {/each}
                {#if c.step === 'implement'}
                  {#each groups as g (g.id)}
                    <li>
                      <button
                        class="task st-{g.task?.status ?? 'todo'}"
                        class:dim={dimTask(g.id)}
                        data-task={g.id}
                        title={g.task?.name ?? g.id}
                        onclick={() => openTask(g.id)}
                      >
                        <b>{g.id}</b>
                        {#if g.task}<small>{$t(`status.${g.task.status}`)}</small>{/if}
                      </button>
                      {#if g.docs.length}
                        <ul class="sub">
                          {#each g.docs as d (d.path)}
                            <li>
                              <button
                                class="doc"
                                class:dim={dimDoc(d.path)}
                                data-doc={d.path}
                                title="{d.title} · {$t('fflow.fromTask', { task: g.id })}"
                                onclick={() => openDoc(d.path)}
                              >
                                {d.path}
                              </button>
                            </li>
                          {/each}
                        </ul>
                      {/if}
                    </li>
                  {/each}
                {/if}
              </ul>
            {/if}
          </div>
        {/each}
      </div>
    </div>
  </div>
</div>

<style>
  .fflow {
    margin-top: 18px;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 18px;
    margin-bottom: 10px;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    margin: 0;
    font-size: 12px;
    color: var(--mute);
  }
  .legend .sk {
    opacity: 0.6;
  }
  .now {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 4px 12px;
    border-radius: var(--r-sm);
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
    font-size: 13px;
  }
  .now i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent);
  }
  .hlbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 14px;
    padding: 8px 12px;
    margin-bottom: 10px;
    border: 1px solid var(--accent);
    border-radius: var(--r-lg);
    background: var(--accent-soft);
    font-size: 13px;
  }
  .hlbar button {
    font-size: 12px;
    padding: 2px 10px;
  }
  .scroll {
    overflow-x: auto;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--panel);
    padding-bottom: 14px;
  }
  svg {
    display: block;
    overflow: visible;
  }
  .rail {
    stroke: var(--line);
    stroke-width: 1.4;
    stroke-dasharray: 3 4;
  }
  .hop {
    fill: none;
    stroke: var(--mute);
    stroke-width: 1.8;
  }
  .loop {
    fill: none;
    stroke: var(--warn);
    stroke-width: 1.6;
    stroke-dasharray: 5 4;
  }
  .looptxt {
    paint-order: stroke;
    stroke: var(--panel);
    stroke-width: 4px;
    font-size: 11px;
    font-weight: 700;
    fill: var(--warn);
    text-anchor: middle;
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
    stroke-width: 1.3;
  }
  .st-done .box {
    fill: var(--ok-soft);
    stroke: var(--ok);
  }
  .st-active .box {
    fill: var(--run-soft);
    stroke: var(--run);
  }
  .node.skipped {
    opacity: 0.45;
  }
  .node.skipped .box {
    fill: var(--bg);
    stroke-dasharray: 5 4;
  }
  .node.current .box {
    stroke: var(--accent);
    stroke-width: 2.6;
  }
  .halo {
    fill: none;
    stroke: var(--accent);
    stroke-opacity: 0.25;
    stroke-width: 5;
  }
  .node:hover .box,
  .node:focus-visible .box {
    stroke: var(--accent);
    stroke-width: 2.6;
  }
  .node:focus-visible .halo {
    stroke-opacity: 0.5;
  }
  .sname {
    font-size: 13.5px;
    font-weight: 650;
    fill: var(--ink);
  }
  .sstate {
    font-size: 11.5px;
    fill: var(--mute);
  }
  .st-done .sname {
    fill: var(--ok);
  }
  .current .sname {
    fill: var(--accent);
  }
  .smk {
    color: var(--mute);
  }
  .st-done .smk {
    color: var(--ok);
  }
  .current .smk {
    color: var(--accent);
  }
  .flag rect {
    fill: var(--warn-soft);
    stroke: color-mix(in srgb, var(--warn) 45%, transparent);
  }
  .flag text {
    font-size: 10.5px;
    font-weight: 600;
    fill: var(--warn);
  }
  .pill rect {
    fill: var(--accent);
  }
  .pill text {
    font-size: 11px;
    font-weight: 700;
    fill: var(--panel);
    text-anchor: middle;
  }
  .dim {
    opacity: 0.25;
  }
  .node.skipped.dim {
    opacity: 0.15;
  }
  .cols {
    display: grid;
    align-items: start;
  }
  .col {
    min-width: 0;
    font-size: 12.5px;
  }
  .col.skipped {
    opacity: 0.6;
  }
  .why,
  .none {
    margin: 8px 0 0 14px;
    color: var(--faint);
    font-size: 12px;
    font-style: italic;
  }
  .arts {
    list-style: none;
    margin: 0 0 0 14px;
    padding: 6px 0 0 10px;
    border-left: 1.5px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .sub {
    list-style: none;
    margin: 3px 0 0 6px;
    padding: 0 0 0 10px;
    border-left: 1.5px dashed var(--line);
  }
  button.doc,
  a.doc,
  button.task,
  button.req,
  button.tchip {
    font: inherit;
    color: var(--ink);
    background: none;
    border: none;
    padding: 0;
    cursor: pointer;
    text-align: left;
    transition: opacity 0.15s;
  }
  .doc {
    display: block;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--accent) !important;
  }
  .doc:hover {
    text-decoration: underline;
  }
  a.chk {
    color: var(--ink) !important;
  }
  a.chk small {
    color: var(--warn);
    font-weight: 600;
  }
  a.chk.complete small {
    color: var(--ok);
  }
  .stories {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 4px;
  }
  .stories code {
    font-size: 11px;
    color: var(--mute);
  }
  .reqs {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 5px;
  }
  button.req {
    font-size: 11px;
    font-weight: 600;
    padding: 1px 7px;
    border-radius: var(--r-sm);
    border: 1px solid var(--line);
    background: var(--accent-soft);
    color: var(--accent);
  }
  button.req.on {
    background: var(--accent-strong);
    border-color: var(--accent-strong);
    color: var(--accent-ink);
  }
  button.req.untasked {
    border: 1px dashed var(--warn);
    background: var(--warn-soft);
    color: var(--warn);
  }
  button.req small {
    margin-left: 4px;
    font-weight: 500;
  }
  .sum {
    font-weight: 600;
  }
  .sum small,
  button.task small {
    display: block;
    font-weight: 400;
    color: var(--mute);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 3px;
    margin-top: 5px;
  }
  button.tchip {
    font-size: 10.5px;
    min-width: 26px;
    padding: 1px 4px;
    text-align: center;
    border-radius: 5px;
    border: 1px solid var(--line);
    background: var(--panel);
  }
  .st-in_progress.tchip,
  .st-in_progress.task {
    border-color: var(--run);
    background: var(--run-soft);
  }
  .st-review.tchip,
  .st-review.task {
    border-color: var(--warn);
    background: var(--warn-soft);
  }
  .st-done.tchip {
    border-color: var(--ok);
    background: var(--ok-soft);
  }
  button.task {
    display: block;
    width: 100%;
    padding: 4px 8px;
    border-radius: var(--r-sm);
    border: 1px solid var(--line);
  }
  button.task b {
    font-size: 12px;
  }
  button.tchip:focus-visible,
  button.task:focus-visible,
  button.doc:focus-visible,
  a.doc:focus-visible,
  button.req:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .round {
    color: var(--warn);
  }
  .round.clean {
    color: var(--ok);
  }
  .warnline {
    color: var(--warn);
    font-weight: 600;
  }
</style>
