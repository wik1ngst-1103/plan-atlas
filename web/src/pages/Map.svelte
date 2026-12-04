<script lang="ts">
  import DagView, { type DagNode } from '../components/DagView.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import { api } from '../lib/api';
  import { drawer } from '../lib/drawer';
  import type { Graph as GraphData } from '../lib/generated/Graph';
  import type { PlanSummary } from '../lib/generated/PlanSummary';
  import { t } from '../lib/i18n';
  import { mapTopic } from '../lib/mapFocus';
  import { planStatus } from '../lib/plans';
  import { sortPlans } from '../lib/planSort';
  import { projectColor } from '../lib/projectColor';
  import { onDataChange } from '../lib/refetch';
  import { scope, setScope } from '../lib/scope';
  import { ensureTopics, refreshTopics, topics } from '../lib/topics';
  import { tick, untrack } from 'svelte';

  /**
   * The knowledge map answers two questions the plan table cannot:
   * "what has the project done in each area?" (plans grouped by topic, with progress)
   * and "which plans build on each other?" (only the plans that declare a link, as
   * small dependency diagrams). Plans with neither are counted, not drawn.
   */
  let graph = $state<GraphData | null>(null);
  let error = $state<string | null>(null);
  let view = $state<'topics' | 'links'>('topics');

  async function load() {
    try {
      graph = await api.get<GraphData>('/api/graph');
      error = null;
    } catch (e) {
      if (!graph) error = (e as Error).message;
    }
  }

  $effect(() => {
    void load();
    ensureTopics();
    return onDataChange(() => {
      void load();
      void refreshTopics();
    });
  });

  const projects = $derived(graph ? [...new Set(graph.nodes.map((n) => n.project))].sort() : []);
  const project = $derived($scope && projects.includes($scope) ? $scope : null);
  const plans = $derived(
    sortPlans(
      (graph?.nodes ?? []).filter((p) => !project || p.project === project),
      { key: 'created', dir: 'desc' },
    ),
  );
  const byId = $derived(new Map(plans.map((p) => [p.id, p])));

  type State = 'todo' | 'in_progress' | 'done';
  const stateOf = (p: PlanSummary): State | null =>
    planStatus(
      p.done_count,
      p.task_count,
      p.tasks.some((x) => x.status !== 'todo'),
    );
  const stateLabel = (p: PlanSummary) => {
    const s = stateOf(p);
    return s ? $t(`planStatus.${s}`) : $t('plan.noTaskList');
  };
  const openPlan = (id: string) => drawer.open({ type: 'plan', plan: id });
  const openTopic = (tag: string) => drawer.open({ type: 'topic', tag });

  // ---- By topic ----
  const ORDER = ['type', 'domain', 'tech'];
  const topicGroups = $derived.by(() => {
    const members = new Map<string, PlanSummary[]>();
    for (const p of plans)
      for (const g of p.tags) (members.get(g) ?? members.set(g, []).get(g)!).push(p);
    const info = new Map($topics.map((x) => [x.tag, x]));
    const cards = [...members].map(([tag, ps]) => {
      const i = info.get(tag);
      return {
        tag,
        group: i?.group ?? tag.split('/')[0],
        label: i?.label ?? tag.split('/').pop() ?? tag,
        desc: i?.desc && i.desc !== i.label ? i.desc : '',
        plans: ps,
        done: ps.reduce((n, p) => n + p.done_count, 0),
        total: ps.reduce((n, p) => n + p.task_count, 0),
      };
    });
    const keys = [
      ...ORDER,
      ...new Set(cards.map((c) => c.group).filter((g) => !ORDER.includes(g))),
    ];
    return keys
      .map((g) => ({
        g,
        cards: cards
          .filter((c) => c.group === g)
          .sort((a, b) => b.plans.length - a.plans.length || a.label.localeCompare(b.label)),
      }))
      .filter((x) => x.cards.length);
  });
  const untagged = $derived(plans.filter((p) => !p.tags.length));
  const groupName = (g: string) => (ORDER.includes(g) ? $t(`group.${g}`) : $t('group.other'));
  const SHOW = 4;
  let expanded = $state<Record<string, boolean>>({});

  // "View on map" from a topic drawer: jump to its card.
  $effect(() => {
    const tag = $mapTopic;
    if (!tag || !graph) return;
    untrack(() => {
      view = 'topics';
      expanded = { ...expanded, [tag]: true };
    });
    void tick().then(() =>
      document
        .getElementById(`topic-${CSS.escape(tag)}`)
        ?.scrollIntoView({ block: 'center', behavior: 'smooth' }),
    );
  });

  // ---- Links ----
  const chains = $derived.by(() => {
    const declared = (graph?.edges ?? []).filter(
      (e) => e.kind.type === 'declared' && byId.has(e.from) && byId.has(e.to) && e.from !== e.to,
    );
    // Union-find over the linked plans.
    const parent = new Map<string, string>();
    const find = (x: string): string => {
      const p = parent.get(x) ?? x;
      if (p === x) return x;
      const r = find(p);
      parent.set(x, r);
      return r;
    };
    for (const e of declared) parent.set(find(e.from), find(e.to));
    const groups = new Map<string, string[]>();
    for (const id of new Set(declared.flatMap((e) => [e.from, e.to])))
      (groups.get(find(id)) ?? groups.set(find(id), []).get(find(id))!).push(id);
    return [...groups.values()]
      .map((ids) => {
        const set = new Set(ids);
        const es = declared.filter((e) => set.has(e.from));
        // "A depends on / extends B": B comes first. "Relates to" is drawn dotted.
        const deps = new Map(ids.map((id) => [id, [] as string[]]));
        for (const e of es) deps.get(e.from)!.push(e.to);
        const ordered = sortPlans(
          ids.map((id) => byId.get(id)!),
          { key: 'created', dir: 'asc' },
        );
        return {
          ids,
          deps: ordered.map((p) => ({ id: p.id, depends_on: deps.get(p.id)! })),
          dotted: new Set(
            es.filter((e) => e.kind.value === 'relates_to').map((e) => `${e.to}>${e.from}`),
          ),
          nodes: ordered.map((p): DagNode => ({
            id: p.id,
            title: p.title,
            status: stateOf(p) ?? 'todo',
            statusLabel: stateLabel(p),
            meta: p.task_count ? `${p.done_count}/${p.task_count}` : undefined,
          })),
        };
      })
      .sort((a, b) => b.ids.length - a.ids.length);
  });
  const linkedCount = $derived(chains.reduce((n, c) => n + c.ids.length, 0));
</script>

<div class="page wide">
  <PageHeader title={$t('map.title')} lead={$t('map.lead')} />

  {#if error}
    <div class="empty">
      {$t('error.load', { message: error })}
      <button onclick={load}>{$t('error.retry')}</button>
    </div>
  {:else if !graph}
    <p class="lead">{$t('common.loading')}</p>
  {:else if !graph.nodes.length}
    <div class="empty">{$t('map.empty')}</div>
  {:else}
    <div class="controls">
      <div class="seg" role="tablist" aria-label={$t('map.viewLabel')}>
        <button role="tab" aria-selected={view === 'topics'} onclick={() => (view = 'topics')}>
          {$t('map.viewTopics')}
        </button>
        <button role="tab" aria-selected={view === 'links'} onclick={() => (view = 'links')}>
          {$t('map.viewLinks')}<span>{chains.length}</span>
        </button>
      </div>
      {#if projects.length > 1}
        <label class="proj">
          <span
            class="swatch"
            style="background:{project ? $projectColor(project) : 'var(--faint)'}"
          ></span>
          <select value={project ?? ''} onchange={(e) => setScope(e.currentTarget.value || null)}>
            <option value="">{$t('map.allProjects')}</option>
            {#each projects as p (p)}<option value={p}>{p}</option>{/each}
          </select>
        </label>
      {/if}
      <span class="count">{$t('map.planCount', { n: plans.length })}</span>
    </div>

    {#if view === 'topics'}
      <p class="intro">{$t('map.topicsIntro')}</p>
      {#each topicGroups as grp (grp.g)}
        <h2 class="sect">{groupName(grp.g)}</h2>
        <div class="cards">
          {#each grp.cards as c (c.tag)}
            {@const more = c.plans.length - SHOW}
            <section class="card" class:focus={$mapTopic === c.tag} id="topic-{c.tag}">
              <header>
                <button class="tname" onclick={() => openTopic(c.tag)}>{c.label}</button>
                <span class="n">
                  {c.plans.length === 1
                    ? $t('map.planOne')
                    : $t('map.planCount', { n: c.plans.length })}
                </span>
              </header>
              {#if c.desc}<p class="desc">{c.desc}</p>{/if}
              {#if c.total}
                <div class="prog">
                  <span class="bar"><b style="width:{(c.done / c.total) * 100}%"></b></span>
                  <span class="num">{c.done}/{c.total}</span>
                </div>
              {/if}
              <ul>
                {#each expanded[c.tag] ? c.plans : c.plans.slice(0, SHOW) as p (p.id)}
                  <li>
                    <span class="st st-{stateOf(p) ?? 'none'}" title={stateLabel(p)}></span>
                    <button class="plink" onclick={() => openPlan(p.id)} title={p.title}>
                      {p.title}
                    </button>
                    {#if !project}<span
                        class="pdot"
                        style="background:{$projectColor(p.project)}"
                        title={p.project}
                      ></span>{/if}
                  </li>
                {/each}
              </ul>
              {#if more > 0}
                <button
                  class="more"
                  onclick={() => (expanded = { ...expanded, [c.tag]: !expanded[c.tag] })}
                >
                  {expanded[c.tag] ? $t('map.showLess') : $t('map.showMore', { n: more })}
                </button>
              {/if}
            </section>
          {/each}
        </div>
      {/each}
      {#if untagged.length}
        <p class="foot">{$t('map.untagged', { n: untagged.length })}</p>
      {/if}
    {:else}
      <p class="intro">{$t('map.linksIntro')}</p>
      {#if !chains.length}
        <div class="empty">{$t('map.noLinks')}</div>
      {/if}
      {#each chains as c, i (c.ids[0])}
        <section class="chain">
          <h2 class="sect">{$t('map.chain', { i: i + 1, n: c.ids.length })}</h2>
          <DagView
            deps={c.deps}
            nodes={c.nodes}
            dotted={c.dotted}
            label={$t('map.chain', { i: i + 1, n: c.ids.length })}
            onopen={openPlan}
            controls={i === 0}
            showCritical={false}
          >
            {#snippet legend()}
              {#if i === 0}
                <span><i class="lg solid"></i>{$t('map.legendDepends')}</span>
                <span><i class="lg dots"></i>{$t('map.legendRelated')}</span>
              {/if}
            {/snippet}
          </DagView>
        </section>
      {/each}
      {#if plans.length - linkedCount > 0}
        <p class="foot">{$t('map.unlinked', { n: plans.length - linkedCount })}</p>
      {/if}
    {/if}
  {/if}
</div>

<style>
  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 16px;
    margin-bottom: 8px;
  }
  .seg {
    display: inline-flex;
    border: 1px solid var(--line-strong);
    border-radius: var(--r);
    overflow: hidden;
  }
  .seg button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border: 0;
    border-radius: 0;
    padding: 6px 14px;
    font-size: 13px;
    background: var(--panel);
    color: var(--mute);
  }
  .seg button + button {
    border-left: 1px solid var(--line);
  }
  .seg button[aria-selected='true'] {
    background: var(--accent-soft);
    color: var(--ink);
  }
  .seg span {
    font: 11px var(--font-mono);
    color: var(--faint);
  }
  .proj {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .swatch,
  .pdot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 2px;
  }
  .count {
    margin-left: auto;
    font: 12px var(--font-mono);
    color: var(--faint);
  }
  .intro {
    color: var(--mute);
    font-size: 13px;
    margin: 8px 0 8px;
    max-width: 80ch;
  }
  .sect {
    font-size: 12px;
    font-weight: 600;
    color: var(--mute);
    margin: 28px 0 10px;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 12px;
  }
  .card {
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    background: var(--panel);
    padding: 12px 14px;
    min-width: 0;
    scroll-margin: 80px;
  }
  .card.focus {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent-soft) 40%, var(--panel));
  }
  header {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
  }
  .tname {
    border: 0;
    background: none;
    padding: 0;
    font-size: 14px;
    font-weight: 600;
    color: var(--ink);
    text-align: left;
  }
  .tname:hover {
    color: var(--accent);
  }
  .n,
  .num {
    flex: none;
    font: 11.5px var(--font-mono);
    color: var(--faint);
  }
  .desc {
    margin: 2px 0 0;
    font-size: 12px;
    color: var(--mute);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .prog {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 10px;
  }
  .prog .bar {
    flex: 1;
    margin: 0;
  }
  ul {
    list-style: none;
    margin: 10px 0 0;
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 28px;
    border-top: 1px solid var(--line);
  }
  .st {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    border: 1.5px solid var(--faint);
  }
  .st-in_progress {
    border-color: var(--run);
    background: var(--run);
  }
  .st-done {
    border-color: var(--ok);
    background: var(--ok);
  }
  .st-none {
    border-style: dashed;
  }
  .plink {
    flex: 1;
    min-width: 0;
    border: 0;
    background: none;
    padding: 0;
    font-size: 13px;
    color: var(--ink);
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .plink:hover {
    color: var(--accent);
    text-decoration: underline;
  }
  .more {
    margin-top: 6px;
    border: 0;
    background: none;
    padding: 0;
    font-size: 12px;
    color: var(--accent);
  }
  .chain + .chain {
    margin-top: 8px;
  }
  .lg {
    display: inline-block;
    width: 22px;
    height: 0;
    margin-right: 6px;
    vertical-align: middle;
    border-top: 1.5px solid var(--mute);
  }
  .lg.dots {
    border-top-style: dotted;
  }
  .foot {
    margin-top: 20px;
    font-size: 13px;
    color: var(--mute);
  }
</style>
