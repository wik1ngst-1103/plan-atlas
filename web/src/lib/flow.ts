import type { Task } from './generated/Task';

/**
 * Layered layout of a plan's tasks for the Flow tab.
 *
 * Tasks are placed in "waves" (columns, left to right): a task's wave is one more
 * than the highest wave of the tasks it depends on, so every task in one wave can
 * run in parallel once the earlier waves are done. Tasks with no dependency in
 * either direction are listed separately as independent.
 */

export type FlowWarning = { code: 'cycle' | 'unknown_dep'; task: string; dep: string };
/** `wave` is 1-based, `row` is 0-based within its wave. */
export type FlowNode = { id: string; wave: number; row: number; critical: boolean };
/**
 * `from` is the dependency, `to` the task that depends on it. An edge that skips
 * waves passes through one reserved slot per skipped wave (`via`, in wave order),
 * so it never runs through another task's box.
 */
export type FlowEdge = {
  from: string;
  to: string;
  critical: boolean;
  broken: boolean;
  via: { wave: number; row: number }[];
};
export type FlowLayout = {
  /** Number of wave columns (0 when every task is independent). */
  waves: number;
  /** Connected tasks only, in plan order. */
  nodes: FlowNode[];
  edges: FlowEdge[];
  /** Tasks with no edge at all (broken edges count as edges), in plan order. */
  independent: string[];
  warnings: FlowWarning[];
};

const SWEEPS = 4;

export function layoutFlow(tasks: Pick<Task, 'id' | 'depends_on'>[]): FlowLayout {
  // 1. Dedupe tasks (first wins) and each task's dependencies.
  const order: string[] = [];
  const deps = new Map<string, string[]>();
  for (const task of tasks) {
    if (deps.has(task.id)) continue;
    order.push(task.id);
    deps.set(task.id, [...new Set(task.depends_on)]);
  }
  const index = new Map(order.map((id, i) => [id, i]));
  const warnings: FlowWarning[] = [];

  // 2. Drop dependencies on tasks outside the plan.
  for (const id of order) {
    deps.set(
      id,
      deps.get(id)!.filter((dep) => {
        if (index.has(dep)) return true;
        warnings.push({ code: 'unknown_dep', task: id, dep });
        return false;
      }),
    );
  }

  // 3. DFS in plan order; an edge back to a task on the stack closes a cycle.
  const broken = new Set<string>();
  const key = (from: string, to: string) => `${from}\u0000${to}`;
  const state = new Map<string, 'open' | 'closed'>();
  const visit = (id: string) => {
    state.set(id, 'open');
    for (const dep of deps.get(id)!) {
      const s = state.get(dep);
      if (s === 'open') {
        broken.add(key(dep, id));
        warnings.push({ code: 'cycle', task: id, dep });
      } else if (!s) visit(dep);
    }
    state.set(id, 'closed');
  };
  for (const id of order) if (!state.has(id)) visit(id);

  const edges: FlowEdge[] = [];
  for (const id of order)
    for (const dep of deps.get(id)!)
      edges.push({
        from: dep,
        to: id,
        critical: false,
        broken: broken.has(key(dep, id)),
        via: [],
      });
  const live = edges.filter((e) => !e.broken);
  const preds = new Map<string, string[]>(order.map((id) => [id, []]));
  const succs = new Map<string, string[]>(order.map((id) => [id, []]));
  for (const e of live) {
    preds.get(e.to)!.push(e.from);
    succs.get(e.from)!.push(e.to);
  }

  // 4. Wave = longest chain of dependencies leading to the task.
  const wave = new Map<string, number>();
  const waveOf = (id: string): number => {
    const known = wave.get(id);
    if (known !== undefined) return known;
    const w = 1 + Math.max(0, ...preds.get(id)!.map(waveOf));
    wave.set(id, w);
    return w;
  };

  const touched = new Set(edges.flatMap((e) => [e.from, e.to]));
  const connected = order.filter((id) => touched.has(id));
  const independent = order.filter((id) => !touched.has(id));
  const waves = Math.max(0, ...connected.map(waveOf));

  // 5. Rows: plan order, then barycenter sweeps to reduce crossings. Edges that
  // skip waves get one placeholder per skipped wave, ordered like a task.
  const columns: string[][] = Array.from({ length: waves }, () => []);
  for (const id of connected) columns[waveOf(id) - 1].push(id);
  const up = new Map<string, string[]>(connected.map((id) => [id, [...preds.get(id)!]]));
  const down = new Map<string, string[]>(connected.map((id) => [id, [...succs.get(id)!]]));
  const slots = new Map<FlowEdge, string[]>();
  live.forEach((e, n) => {
    const [a, b] = [waveOf(e.from), waveOf(e.to)];
    if (b - a < 2) return;
    const chain = [e.from];
    for (let w = a + 1; w < b; w++) {
      const slot = `\u0000${n}:${w}`;
      columns[w - 1].push(slot);
      up.set(slot, []);
      down.set(slot, []);
      chain.push(slot);
    }
    chain.push(e.to);
    for (let i = 1; i < chain.length; i++) {
      down.get(chain[i - 1])!.push(chain[i]);
      up.get(chain[i])!.push(chain[i - 1]);
    }
    // The direct link is replaced by the chain for ordering purposes.
    down.set(
      e.from,
      down.get(e.from)!.filter((x) => x !== e.to),
    );
    up.set(
      e.to,
      up.get(e.to)!.filter((x) => x !== e.from),
    );
    slots.set(e, chain.slice(1, -1));
  });
  const row = new Map<string, number>();
  const setRows = (col: string[]) => col.forEach((id, i) => row.set(id, i));
  columns.forEach(setRows);
  for (let s = 0; s < SWEEPS; s++) {
    const downward = s % 2 === 0;
    const range = downward ? columns.keys() : [...columns.keys()].reverse();
    for (const k of range) {
      const col = columns[k];
      const weight = new Map(
        col.map((id, i) => {
          const near = (downward ? up : down).get(id)!;
          const w = near.length ? near.reduce((a, n) => a + row.get(n)!, 0) / near.length : i;
          return [id, w] as const;
        }),
      );
      col.sort((a, b) => weight.get(a)! - weight.get(b)! || row.get(a)! - row.get(b)!);
      setRows(col);
    }
  }
  for (const [e, chain] of slots)
    e.via = chain.map((slot, i) => ({ wave: waveOf(e.from) + 1 + i, row: row.get(slot)! }));

  // 6. Critical path: the longest chain, ties broken by plan order.
  const onPath = new Set<string>();
  const criticalEdges = new Set<string>();
  if (waves >= 2) {
    const earliest = (ids: string[]) =>
      ids.reduce((a, b) => (index.get(b)! < index.get(a)! ? b : a));
    let cur = earliest(connected.filter((id) => waveOf(id) === waves));
    onPath.add(cur);
    while (waveOf(cur) > 1) {
      const prev = earliest(preds.get(cur)!.filter((p) => waveOf(p) === waveOf(cur) - 1));
      criticalEdges.add(key(prev, cur));
      onPath.add(prev);
      cur = prev;
    }
  }
  for (const e of edges) e.critical = criticalEdges.has(key(e.from, e.to));

  return {
    waves,
    nodes: connected.map((id) => ({
      id,
      wave: waveOf(id),
      row: row.get(id)!,
      critical: onPath.has(id),
    })),
    edges,
    independent,
    warnings,
  };
}

/** `id` plus all its transitive dependencies and dependents over non-broken edges. */
export function lineage(layout: FlowLayout, id: string): Set<string> {
  const live = layout.edges.filter((e) => !e.broken);
  const seen = new Set([id]);
  for (const [from, to] of [
    ['to', 'from'],
    ['from', 'to'],
  ] as const) {
    const stack = [id];
    while (stack.length) {
      const cur = stack.pop()!;
      for (const e of live) {
        if (e[from] !== cur || seen.has(e[to])) continue;
        seen.add(e[to]);
        stack.push(e[to]);
      }
    }
  }
  return seen;
}
