# Plan Flow Tab Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a third plan tab "Flow / Luồng" that draws the plan's tasks as a left-to-right layered dependency diagram (waves, parallel tasks, independent tasks, critical path).

**Architecture:** A pure layout function `layoutFlow` in `web/src/lib/flow.ts` turns `Task[]` into waves/rows/edges/warnings; a Svelte component `FlowView.svelte` draws that layout as SVG and opens the task drawer on click; `Plan.svelte` and `router.ts` gain the `flow` tab. Frontend only — no Rust, no plan-format change.

**Tech Stack:** Svelte 5 (runes), TypeScript, Vite, Vitest + @testing-library/svelte. Commands run from `web/`.

**Spec:** `docs/superpowers/specs/2026-12-01-plan-flow-tab-design.md`

## Global Constraints

- No new npm dependencies. Gzipped JS must stay ≤ 200 KB (`npm run size`).
- `npm run check` (svelte-check `--fail-on-warnings`), `npm test` must pass.
- Every user-visible string goes through i18n; `locales/en.json` and `locales/vi.json` must have identical keys (enforced by `i18n.test.ts`).
- Colors only from existing CSS tokens (`--run`, `--run-soft`, `--warn`, `--warn-soft`, `--ok`, `--ok-soft`, `--type`, `--mute`, `--line`, `--accent`, …) so light/dark both work.
- Clicking a task opens the right-hand drawer (`drawer.open({ type: 'task', plan, task })`), never navigates.
- Work directly on `main`; no branches or worktrees.

## Review Focus

1. **Duplicate task ids** in one plan (hand-edited file) — first occurrence is used, later duplicates are ignored, nothing crashes. → test in Task 1.
2. **Self-dependency** (`TASK-001` depends on `TASK-001`) — treated as a cycle warning, task still drawn. → test in Task 1.
3. **Repeated entries in `depends_on`** (`[TASK-001, TASK-001]`) — one edge, not two. → test in Task 1.
4. **Long task names / many tasks in one wave** — names are truncated in the box, full name in `<title>` tooltip; the diagram scrolls horizontally instead of overflowing the page. → test in Task 2 (title present).
5. **Plan reloads while on the Flow tab** (live status change) — the box color updates without the tab resetting to Document. → covered by Task 3 manual check.

---

### Task 1: Layout algorithm (`flow.ts`)

**Files:**
- Create: `web/src/lib/flow.ts`
- Test: `web/src/lib/flow.test.ts`

**Interfaces:**
- Consumes: `Task` from `./generated/Task` (only `id`, `depends_on` are read).
- Produces:
  ```ts
  export type FlowWarning = { code: 'cycle' | 'unknown_dep'; task: string; dep: string };
  export type FlowNode = { id: string; wave: number; row: number; critical: boolean }; // wave 1-based, row 0-based within wave
  export type FlowEdge = { from: string; to: string; critical: boolean; broken: boolean }; // from = dependency, to = dependent
  export type FlowLayout = {
    waves: number;            // number of wave columns (0 when every task is independent)
    nodes: FlowNode[];        // connected tasks only, in plan order
    edges: FlowEdge[];
    independent: string[];    // tasks with no edge at all (broken edges count as edges), plan order
    warnings: FlowWarning[];
  };
  export function layoutFlow(tasks: Pick<Task, 'id' | 'depends_on'>[]): FlowLayout;
  /** `id` plus all its transitive dependencies and dependents over non-broken edges. */
  export function lineage(layout: FlowLayout, id: string): Set<string>;
  ```

Algorithm (in this order):
1. Dedupe tasks by id (first wins); dedupe each `depends_on`.
2. Dep ids not in the plan → `{code:'unknown_dep', task, dep}`, no edge.
3. DFS in plan order over dependency edges (`task → its deps`); an edge to a node on the current DFS stack (including self) is `broken: true` and yields `{code:'cycle', task, dep}`.
4. `wave(t) = 1 + max(wave(dep))` over non-broken edges; no deps → 1.
5. Initial row order per wave = plan order; then 4 barycenter sweeps (alternate: order wave k by mean row of its deps in wave <k, then by mean row of dependents in wave >k; nodes without neighbours on that side keep their position; stable sort).
6. Critical path = longest chain by node count over non-broken edges. End node = highest wave, ties → earliest in plan order; walk back picking the dep with `wave = current-1`, ties → earliest in plan order. Mark nodes and the edges between consecutive chain nodes `critical`. Chain of length 1 → nothing critical.

- [ ] **Step 1: Write the failing tests** in `flow.test.ts`, helper `t(id, ...deps)` building `{ id, depends_on: deps }`:
  - `empty_plan`: `layoutFlow([])` → `{ waves: 0, nodes: [], edges: [], independent: [], warnings: [] }`.
  - `straight_chain`: A; B←A; C←B → waves 3; A/B/C waves 1/2/3, all rows 0; all three nodes and both edges `critical`.
  - `diamond`: T1; T2←T1; T3←T1; T4←T2,T3 → waves T1=1, T2=2, T3=2, T4=3; T2 row 0, T3 row 1; critical nodes `[T1,T2,T4]`; critical edges `T1>T2`, `T2>T4` only.
  - `independent_tasks`: A; B←A; C (no deps, nobody depends on it) → `independent: ['C']`, C not in `nodes`; `waves: 2`.
  - `all_independent`: A, B → `waves: 0`, `nodes: []`, `independent: ['A','B']`.
  - `multiple_roots`: A; B; C←A,B → A and B wave 1 rows 0/1, C wave 2.
  - `cycle`: A←B; B←A → exactly one edge `broken: true`, one warning `{code:'cycle'}`; both in `nodes`, neither in `independent`; no infinite loop.
  - `self_dependency`: A←A → warning `{code:'cycle', task:'A', dep:'A'}`; A in `nodes` (wave 1), not independent.
  - `unknown_dep`: A←ZZZ → warning `{code:'unknown_dep', task:'A', dep:'ZZZ'}`, no edge, A independent.
  - `duplicate_ids_and_deps`: A; A (duplicate); B←A,A → one node A, one edge A>B.
  - `barycenter_reduces_crossing`: A; B; C←B; D←A → wave 2 order `[D, C]` (D row 0, C row 1).
  - `lineage`: in `diamond`, `lineage(l,'T2')` = `{T1,T2,T4}`; `lineage(l,'T4')` = `{T1,T2,T3,T4}`.

- [ ] **Step 2: Run to verify they fail**
  Run: `cd web && npx vitest run src/lib/flow.test.ts` — Expected: FAIL (module not found).

- [ ] **Step 3: Implement `layoutFlow` and `lineage`** in `web/src/lib/flow.ts` per the algorithm above. Header comment explaining waves = parallelizable groups.

- [ ] **Step 4: Run to verify they pass**
  Run: `cd web && npx vitest run src/lib/flow.test.ts` — Expected: all PASS.

- [ ] **Step 5: Commit**
  ```bash
  git add web/src/lib/flow.ts web/src/lib/flow.test.ts
  git commit -m "feat(web): layered layout for plan task dependencies"
  ```

---

### Task 2: `FlowView.svelte` diagram

**Files:**
- Create: `web/src/components/FlowView.svelte`
- Create: `web/src/components/FlowView.test.ts`
- Modify: `web/src/locales/en.json`, `web/src/locales/vi.json`

**Interfaces:**
- Consumes: `layoutFlow`, `lineage`, `FlowLayout` (Task 1); `drawer` from `../lib/drawer`; `Pips`, `StatusChip` components; `t` from `../lib/i18n`.
- Produces: component props
  ```ts
  { planId: string; tasks: Task[]; running?: Set<string> } // running = task ids with live agents
  ```

Drawing rules (constants at top of the script): box `W=210`, `H=64`, column gap `GX=80`, row gap `GY=18`, padding 24, header row 28 for "Wave N" labels. Box at `x = pad + (wave-1)*(W+GX)`, `y = pad + header + row*(H+GY)`. Edge path: cubic Bézier from `(x1+W, y1+H/2)` to `(x2, y2+H/2)` with control points at horizontal midpoint. SVG `width/height` computed from layout; wrapper `div.flow` has `overflow-x: auto`.

- Box: `<g class="node st-{status}" class:critical class:running class:dim role="button" tabindex="0" aria-label="{id} · {name} · {status label}">`, inside: `<title>{id} · {name}</title>`, id line, name truncated to ~26 chars with `…`, and a status/complexity line (status icon text + `Pips` via `<foreignObject>` or simple SVG rects — builder's choice).
- Edges: `class:critical`, `class:broken` (dashed, `--warn` stroke — there is no red token); arrowhead via `<marker>`.
- Hover/focus on a box sets `hovered`; nodes/edges outside `lineage(layout, hovered)` get `dim` (opacity .3).
- Click or Enter/Space → `drawer.open({ type: 'task', plan: planId, task: id })`.
- `running` boxes get a soft pulsing outline (CSS animation, disabled under `prefers-reduced-motion`).
- Independent tasks: below the SVG, a labeled strip `flow.independent` rendering the same box markup in a flex-wrap row (plain HTML buttons are fine).
- Warnings: `div.warnbox` listing each warning via `flow.warnCycle` / `flow.warnUnknown`.
- Legend line under the lead: parallel = same column, critical path = bold line.

i18n keys (en / vi):
- `plan.tabFlow`: "Flow" / "Luồng"
- `flow.lead`: "Tasks left to right in the order they can be done. Tasks in the same column can run in parallel; click a task for details." / "Các việc xếp từ trái sang phải theo thứ tự có thể làm. Việc cùng cột có thể chạy song song; bấm vào việc để xem chi tiết."
- `flow.wave`: "Wave {n}" / "Đợt {n}"
- `flow.independent`: "Independent" / "Độc lập"
- `flow.legendParallel`: "Same column = can run in parallel" / "Cùng cột = chạy song song được"
- `flow.legendCritical`: "Bold line = longest chain (critical path)" / "Đường đậm = chuỗi dài nhất (critical path)"
- `flow.warnCycle`: "{task} and {dep} depend on each other in a loop" / "{task} và {dep} phụ thuộc vòng tròn vào nhau"
- `flow.warnUnknown`: "{task} depends on {dep}, which is not in this plan" / "{task} phụ thuộc {dep}, nhưng việc này không có trong plan"

- [ ] **Step 1: Write the failing tests** in `FlowView.test.ts` (style of `TaskRow.test.ts`: `setLocale('en')`, `afterEach` cleanup + `drawer.close()`), tasks built with full `Task` fields:
  - `renders_one_box_per_connected_task_and_wave_labels`: diamond plan → 4 elements matching `[role=button]` inside `svg`, text `Wave 1`, `Wave 3` present.
  - `click_opens_task_drawer`: click box `TASK-002` → `get(drawer)[0]` equals `{ type: 'task', plan: 'PLAN-x-001', task: 'TASK-002' }`, `location.hash` unchanged.
  - `enter_key_opens_drawer`: keydown Enter on a box → drawer has 1 item.
  - `independent_strip`: plan with an unconnected task → text `Independent` and that task's id shown outside the svg.
  - `shows_warnings`: A←ZZZ → text `TASK-A depends on ZZZ, which is not in this plan`.
  - `long_name_has_full_title`: a 80-char name → a `<title>` element contains the full name.
  - `running_class`: `running = new Set(['TASK-001'])` → that box has class `running`.

- [ ] **Step 2: Run to verify they fail**
  Run: `cd web && npx vitest run src/components/FlowView.test.ts` — Expected: FAIL.

- [ ] **Step 3: Implement `FlowView.svelte` and add the i18n keys** per the rules above.

- [ ] **Step 4: Run tests**
  Run: `cd web && npx vitest run src/components/FlowView.test.ts src/lib/i18n.test.ts` — Expected: PASS.

- [ ] **Step 5: Commit**
  ```bash
  git add web/src/components/FlowView.svelte web/src/components/FlowView.test.ts web/src/locales/en.json web/src/locales/vi.json
  git commit -m "feat(web): flow diagram component for plan tasks"
  ```

---

### Task 3: Wire the Flow tab into routing and the plan page

**Files:**
- Modify: `web/src/lib/router.ts` (`PlanTab`, `parseRoute`)
- Modify: `web/src/lib/router.test.ts`
- Modify: `web/src/pages/Plan.svelte` (subtabs nav ~line 330, tab body ~line 339)
- Modify: `README.md`, `README.vi.md` (one feature bullet each)

**Interfaces:**
- Consumes: `FlowView` (Task 2).
- Produces: `export type PlanTab = 'docs' | 'tasks' | 'flow';`

- [ ] **Step 1: Write the failing router test** — add to `router_parses_all_routes`:
  ```ts
  expect(parseRoute('#/plan/P/flow')).toEqual({ page: 'plan', plan: 'P', tab: 'flow' });
  expect(parseRoute('#/plan/P/flow/x')).toEqual({ page: 'plan', plan: 'P', tab: 'flow' });
  expect(formatRoute({ page: 'plan', plan: 'P', tab: 'flow' })).toBe('#/plan/P/flow');
  ```

- [ ] **Step 2: Run** `cd web && npx vitest run src/lib/router.test.ts` — Expected: FAIL.

- [ ] **Step 3: Update `router.ts`** — `'flow'` parsed like `'tasks'` (no anchor); anything else still falls back to `docs`.

- [ ] **Step 4: Run** `cd web && npx vitest run src/lib/router.test.ts` — Expected: PASS.

- [ ] **Step 5: Update `Plan.svelte`**
  - Third link in `.subtabs` after Tasks: `🔀 {$t('plan.tabFlow')}` → `#/plan/<id>/flow`, `class:on={tab === 'flow'}`.
  - Tab body: `{:else if tab === 'flow'}` → if `total`: `<p class="lead tasks-lead">{$t('flow.lead')}</p>` + `<FlowView planId={plan.id} tasks={plan.tasks} {running} />`, else the existing `plan.noTasks` empty state.
  - `const running = $derived(new Set($activity.filter((a) => a.plan_id === id && a.agents.length > 0).map((a) => a.task_id)));`

- [ ] **Step 6: README** — add to Features in both files: "**Flow view.** Each plan has a Flow tab showing which tasks depend on each other, which can run in parallel and the critical path." (vi: "**Sơ đồ luồng.** Mỗi plan có tab Luồng cho thấy việc nào phụ thuộc việc nào, việc nào chạy song song được và chuỗi dài nhất.")

- [ ] **Step 7: Full verification**
  Run: `cd web && npm run check && npm test && npm run build && npm run size`
  Expected: 0 errors/warnings, all tests pass, size ≤ 200 KB.
  Then `cd .. && cargo build` and run the app; with agent-browser open a plan that has dependencies, check the Flow tab in light and dark, click a box (drawer opens, tab stays `flow`), change a task status from the drawer (box color updates, still on Flow tab), take a screenshot.

- [ ] **Step 8: Commit**
  ```bash
  git add web/src/lib/router.ts web/src/lib/router.test.ts web/src/pages/Plan.svelte README.md README.vi.md
  git commit -m "feat(web): Flow tab on the plan page"
  ```
