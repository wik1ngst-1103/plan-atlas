---
title: Spec lineage and resume
tags: [type/feature, domain/backend, domain/frontend, type/docs]
related:
  - { to: PLAN-plan-atlas-001, type: extends }
---

# Spec Lineage & Resume Implementation Plan

## 01. Overview

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every piece of work starts from a confirmed spec (a feature, a small spec, or a fix plan pointing at an existing requirement), spec changes are logged and invalidate old evidence, and any session can ask Plan Atlas where the work stands and what to do next.

**Architecture:** Three additive pieces on top of Evidence. (1) Linking: `Plan.fixes` (requirement references of one feature), `FeatureMeta.kind` (`feature` | `small`) and `FeatureMeta.changes` (a server-written change log); `create_plan` refuses unlinked plans. (2) Coverage: the Evidence derivation also takes the tasks of fix plans and ignores evidence older than a requirement's last change. (3) Resume: a pure builder turns spec + plans + evidence (+ git) into a `ResumeBrief`, served by a new MCP tool, a CLI command and a REST route.

**Tech Stack:** Rust (axum, rusqlite, rmcp, serde, ts-rs, clap), Svelte 5 + Vite + TypeScript, vitest. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-03-spec-lineage-resume-design.md` (Vietnamese). Section numbers below (§N) refer to it. "Evidence" means `docs/superpowers/specs/2026-12-03-evidence-coverage-design.md` and its plan.

**Prerequisite:** the Evidence plan (`docs/superpowers/plans/2026-12-03-evidence-coverage.md`) is implemented and merged into the branch you start from. If `src/evidence/` or `src/feature/coverage.rs` does not exist, stop and tell the user.

### Source of truth

**The spec is the source of truth. This plan is only a route through it.**

- Read the whole spec (and the Evidence spec it builds on) before TASK-001; re-read the sections a task cites before starting that task.
- Where this plan and the spec disagree, the spec wins. Follow the spec and record the difference in the PR description under "Plan deviations".
- Where this plan is silent, the spec decides. Where both are silent, follow the existing code's conventions and note the choice.
- This plan names types and functions as the Evidence plan defined them. Before TASK-001, compare those names with the merged code and use the names that are actually there; list every difference under "Plan deviations". Names introduced by this plan are choices the spec leaves to the builder (§12): keep them so tasks fit together. Behavior, formats, tables and limits come from the spec and may not be changed.
- If the spec turns out to be wrong or impossible against the real code, stop that task and ask the user. Do not silently pick a different behavior. Never edit the spec to match the code.
- A task is done only when its tests pass **and** its behavior matches the cited spec sections.

### Global Constraints

- RAM idle ≤ 40 MB with 1,000 plans (`scripts/bench-memory.sh`); JS gzip ≤ 200 KB (`npm run size`); binary ≤ 20 MB (§2).
- No new cargo or npm dependencies. The web app uses `npm`.
- Exactly one new MCP tool (`resume`, 19 in total); still 10 skills (§7.2, §9).
- No new hook event and no new write action on the web (§2, §8).
- Existing flat plans (no `feature`, no `fixes`) keep their ids, paths and content and stay readable and updatable (§10).
- New fields on serialized types carry `#[serde(default)]`; a spec without `kind` is `feature`, without `changes` has none (§10).
- `fixes` in a plan's frontmatter is server-managed: `update_plan` re-applies the stored value whatever the agent sends (§5.1).
- The resume brief is derived only from files in the store, evidence and the git repository; the handoff note is returned as a path, never inlined as fact (§2, §7.3).
- Import paths (`plan-atlas import`, web import, `~/.claude/plans`) never require a spec (§3).
- Every new UI string exists in `web/src/locales/en.json` and `vi.json`.
- CI gates: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cd web && npm run check && npm test && npm run build && npm run size`.
- Test names and their asserted values in this plan are binding; the harness around them follows the style already used in each test file.

### Review Focus

1. A fix plan whose target feature folder was deleted or renamed by hand → the plan still opens, shows a warning, and nothing panics when coverage or resume is computed (pinned in TASK-003, TASK-007).
2. `update_plan` on a fix plan with `fixes:` removed or changed in the submitted Markdown → the stored `fixes` survives unchanged (pinned in TASK-002).
3. `update_spec` that only reorders or re-indents requirements → logged with empty `added` / `removed` / `changed`; no evidence is discarded (pinned in TASK-004).
4. A dependency cycle or a `depends_on` naming an unknown task in a plan being resumed → the brief is still produced; such tasks are simply never in `next` (pinned in TASK-007).
5. A project with open work but no git repository, or `resume` run outside the project directory → brief without `lost_commits`, no error (pinned in TASK-007, TASK-008).

## 02. Requirements & Scope

In scope: everything under "Mục tiêu" in spec §2: the three entry paths, small specs, fix plans and their effect on the origin feature, the spec change log, the resume brief over MCP / CLI / REST, the web changes of §8, skills and the README / site rewrite of §9.

Out of scope (spec §2 "Không làm", §13): installers for other agents, guessing which requirement a bug belongs to, a `SessionStart` hook, cross-project or multi-feature fix plans, automatic promotion of small specs, issue-tracker sync, editing specs on the web, migrating old plans.

Order required by §12: fix plans and the change log (data) before resume; web and docs last.

## 03. Technical Analysis

### Current Architecture (after Evidence)

- `src/mcp.rs::create_plan` writes a flat plan in the project directory, or `plan.md` inside a feature when `feature_id` is given; `with_frontmatter(md, id, project, created, feature)` overwrites the server-managed keys. `update_plan` re-applies them.
- `src/feature/ops.rs::create_feature_op` numbers and creates the feature folder and writes `spec.md` with a `FeatureMeta` frontmatter (`with_spec_frontmatter`); `update_spec_op` rewrites the body and moves a `converged` spec back to `active` when the body changed.
- `src/feature/coverage.rs::derive_coverage(spec, plan, completions, confirmed)` returns `Coverage { requirements: Vec<ReqCoverage>, counts }`; `load_feature` fills `derived.coverage` and `feature.evidence`. `src/index.rs::index_file` on a file inside a feature folder reindexes the whole folder.
- `src/evidence/`: `Completion { task, at, via, covers, commits, checks, edits_observed, note }`, `read_completions`, `read_confirmed`, `append_confirmation`, `verify_commit`, `task_level`.
- Skill `plan-atlas` routes work to "Feature" or "Plain plan"; plain plans carry no link to any spec.

### Proposed Architecture

```
src/plan/model.rs        Plan.fixes: Vec<String>
src/feature/model.rs     FeatureKind, FeatureMeta.kind, SpecChange, FeatureMeta.changes
src/lineage.rs           ReqRef parsing/validation, fix-plan side effects, spec diff
src/feature/coverage.rs  derive_coverage also takes fix plans and requirement change times
src/resume.rs            ResumeBrief and its pure builder
```

Fix plans stay flat files in the project directory. SQLite (schema v6) stores each plan's target feature id so a feature can find its fix plans without scanning the directory, and indexing a fix plan reindexes its target feature.

## 04. Task Breakdown

### TASK-001: `fixes` on plans — model, parsing, index
- complexity: 3
- depends_on: []
- status: todo

Spec: §5.1 (format), §5.2 (indexing), §10.

**Files:**
- Create: `src/lineage.rs`
- Modify: `src/lib.rs`, `src/plan/model.rs`, `src/plan/parse.rs`, `src/store/mod.rs` (schema v6), `src/store/plans.rs`, `src/index.rs`
- Test: `tests/lineage.rs`, `tests/plan_parse.rs`, `tests/store.rs`, `tests/index.rs`

**Interfaces — Produces:**

```rust
// plan/model.rs
pub struct Plan { /* existing */ #[serde(default)] pub fixes: Vec<String> }   // "FEAT-shop-003/FR-002", from frontmatter

// lineage.rs
#[derive(Debug, Clone, PartialEq, Eq)] pub struct ReqRef { pub feature_id: String, pub req: String }
/// "FEAT-shop-003/FR-002" → ReqRef. Both parts must pass `ops::valid_id`.
pub fn parse_req_ref(s: &str) -> Option<ReqRef>;
/// The single feature a plan's `fixes` point at; None when empty, unparsable or mixed.
pub fn fixes_target(fixes: &[String]) -> Option<String>;

// store/plans.rs
impl Store {
    /// Plans whose fixes target this feature, in plan-id order.
    pub fn fix_plans_for(&self, feature_id: &str) -> Result<Vec<Plan>>;
}
```

Schema v6: column `fixes_feature TEXT` on `plans` (check-then-`ALTER TABLE`, as `add_feature_column`), filled from `fixes_target` on upsert, indexed. The migration clears plan hashes so every plan is re-read once (as `MIGRATE_V4` does). `index_file`: after upserting a flat plan with a `fixes_target`, reindex that feature's folder if it exists; when a fix plan's file is deleted, reindex the feature it targeted.

A plan whose `fixes` is unparsable, mixed, or names a feature or requirement that does not exist gets a warning (`invalid_fixes`) and is otherwise a normal plan.

- [ ] **Step 1: Write the failing tests:**

```rust
// tests/lineage.rs
#[test] fn parses_a_requirement_reference()          // "FEAT-shop-003/FR-002" → {FEAT-shop-003, FR-002}
#[test] fn rejects_malformed_references()            // "FR-002", "FEAT-shop-003/", "a/b/c", "../x/FR-1", "" → None
#[test] fn fixes_target_requires_one_feature()       // two refs of one feature → Some; two features → None; [] → None
// tests/plan_parse.rs
#[test] fn fixes_is_read_from_frontmatter()
#[test] fn plan_without_fixes_has_none()
// tests/store.rs
#[test] fn v5_database_migrates_to_v6()
#[test] fn fix_plans_for_returns_only_plans_targeting_the_feature()
// tests/index.rs
#[test] fn indexing_a_fix_plan_reindexes_its_feature()
#[test] fn deleting_a_fix_plan_reindexes_its_feature()
#[test] fn fix_plan_for_a_missing_feature_gets_a_warning()   // warning code "invalid_fixes", plan still indexed
```

- [ ] **Step 2:** Run `cargo test --test lineage --test plan_parse --test store --test index`. Expected: FAIL to compile.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS. Commit regenerated `web/src/lib/generated/` files.
- [ ] **Step 5:** Commit: `feat(plan): fixes references and fix-plan index`.

### TASK-002: `create_plan` linking rules and fix-plan side effects
- complexity: 4
- depends_on: [TASK-001]
- status: todo

Spec: §3, §5.1, §5.2 (steps 1–3), §10.

**Files:**
- Modify: `src/mcp.rs` (`CreatePlanArgs`, `create_plan`, `update_plan`, `with_frontmatter`, descriptions), `src/lineage.rs`
- Test: `tests/mcp.rs`, `tests/import.rs`

**Interfaces — Produces:**

```rust
// mcp.rs — CreatePlanArgs gains
/// Requirement references this plan fixes, e.g. ["FEAT-shop-003/FR-002"]. All of one feature.
pub fixes: Option<Vec<String>>,

// lineage.rs
/// Each ref exists (feature in `project`, requirement in its spec), all of one feature. Returns that feature.
pub fn validate_fixes(store: &Store, project: &str, fixes: &[String]) -> Result<Feature, OpError>;
/// Under the feature's lock: append `confirmed: false` for each requirement that is currently
/// confirmed, move a converged spec back to active, reindex the feature.
pub fn apply_fix_opened(store: &Store, tax: &Taxonomy, paths: &Paths, feature_id: &str, reqs: &[String]) -> Result<(), OpError>;
```

`create_plan` rules, checked before anything is written:

| `feature_id` | `fixes` | Result |
|---|---|---|
| set | unset | as today |
| unset | non-empty | `validate_fixes`, write a flat plan with frontmatter `fixes`, then `apply_fix_opened` |
| set | set | `Invalid`: use one of the two |
| unset | unset or empty | `Invalid`, message naming the three paths of §3 (feature → `create_feature` then `create_plan` with `feature_id`; fixing an existing requirement → `fixes`; anything else → `create_feature` with `kind: "small"`) |

`with_frontmatter` writes `fixes` as a server-managed key; `update_plan` passes the stored plan's `fixes` so the agent cannot change or drop it. Lock order when both are held: project directory, then feature directory (as `create_plan_in_feature` does).

- [ ] **Step 1: Write the failing tests** in `tests/mcp.rs`:

```rust
async fn create_plan_without_any_link_is_refused()          // error text contains "feature_id", "fixes" and "small"
async fn create_plan_with_feature_id_still_works()
async fn create_plan_with_fixes_writes_a_linked_flat_plan() // file in <project>/, frontmatter fixes: [FEAT-shop-001/FR-001]
async fn create_plan_rejects_bad_fixes()                    // unknown feature; unknown requirement; other project; two features; fixes + feature_id
async fn opening_a_fix_revokes_confirmation_and_reactivates()// FR-001 confirmed, feature converged → requirement not confirmed, status active
async fn update_plan_cannot_change_or_drop_fixes()          // send markdown without fixes, and with a different fixes → stored value unchanged
async fn existing_unlinked_plan_can_still_be_updated()      // seed a flat plan file, update_plan + start_task succeed
```

and in `tests/import.rs`: `import_still_accepts_plans_without_a_spec`.

- [ ] **Step 2:** Run `cargo test --test mcp --test import`. Expected: FAIL.
- [ ] **Step 3:** Implement. Update existing tests that create unlinked plans through MCP: seed the file directly or give them a link, as each test's purpose requires.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS.
- [ ] **Step 5:** Commit: `feat(mcp): every new plan links to a spec`.

### TASK-003: Coverage includes fix plans
- complexity: 4
- depends_on: [TASK-001]
- status: todo

Spec: §5.2 (derivation, `fix_plans`).

**Files:**
- Modify: `src/feature/coverage.rs`, `src/feature/load.rs`, `src/index.rs` (pass fix plans into the load), `src/feature/ops.rs` (`confirm_requirement_op`), `src/server/routes.rs`
- Test: `tests/coverage.rs`, `tests/feature_load.rs`, `tests/feature_ops.rs`, `tests/api.rs`

**Interfaces — Produces:**

```rust
// coverage.rs
pub struct FixPlan<'a> { pub plan: &'a Plan, pub completions: &'a BTreeMap<String, Completion> }
pub struct ReqCoverage { /* existing */ #[serde(default)] pub fix_plans: Vec<String> }   // plan ids, plan-id order
pub fn derive_coverage(spec: &Spec, plan: Option<&Plan>, completions: &BTreeMap<String, Completion>,
    confirmed: &BTreeSet<String>, fix_plans: &[FixPlan<'_>], changed_at: &BTreeMap<String, String>) -> Coverage;
// load.rs
pub struct FixPlanSummary { pub plan_id: String, pub title: String, pub fixes: Vec<String>, pub done: u32, pub total: u32 }
pub struct Feature { /* existing */ #[serde(default)] pub fix_plans: Vec<FixPlanSummary> }
```

(`changed_at` is consumed in TASK-004; pass an empty map here.) Rules of spec §5.2: a fix plan is **open** when it has a task that is not `done` or has no task at all. A requirement named in the `fixes` of an open fix plan is `Planned`, above every row of the Evidence table including human confirmation. Once all of a requirement's fix plans are finished, **every** task of those plans counts as covering it (task `covers` is not consulted in fix plans), together with the main plan's covering tasks, and the Evidence table applies. Task ids in `ReqCoverage.tasks` from a fix plan are written `<plan_id>/<task_id>`.

`confirm_requirement_op` (Evidence) returns `OpError::Invalid` naming the open fix plan when asked to confirm such a requirement (revoking stays allowed); the REST route maps it to 400. The loader gets the fix plans from `Store::fix_plans_for` and reads each one's evidence file; `Feature.evidence` stays the main plan's.

- [ ] **Step 1: Write the failing tests** in `tests/coverage.rs`:

```rust
#[test] fn open_fix_task_makes_a_verified_requirement_planned()
#[test] fn fix_done_without_evidence_is_claimed()
#[test] fn fix_done_with_passing_check_restores_verified()
#[test] fn every_fix_task_covers_every_fixed_requirement()       // task covers [FR-009] in a plan fixing FR-001 → counts for FR-001, FR-009 untouched
#[test] fn open_fix_plan_beats_human_confirmation()              // confirmed + open fix → Planned
#[test] fn fix_plan_without_tasks_is_open()                      // requirement Planned
#[test] fn all_fix_tasks_must_be_verified_to_restore_verified()  // one fix task Claimed → Claimed
#[test] fn fix_plan_ids_are_listed_on_the_requirement()          // fix_plans == ["PLAN-shop-021"], tasks contains "PLAN-shop-021/TASK-001"
#[test] fn requirement_without_fix_plans_is_unchanged()
```

and in `tests/feature_load.rs`: `feature_lists_its_fix_plans`, `fix_plan_pointing_at_a_removed_requirement_is_ignored_for_coverage`; in `tests/feature_ops.rs`: `confirming_a_requirement_with_an_open_fix_is_refused`; in `tests/api.rs`: `confirm_with_open_fix_is_400`.

- [ ] **Step 2:** Run `cargo test --test coverage --test feature_load`. Expected: FAIL to compile.
- [ ] **Step 3:** Implement; update existing callers of `derive_coverage`.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS.
- [ ] **Step 5:** Commit: `feat(feature): fix plans count toward requirement coverage`.

### TASK-004: Spec change log
- complexity: 4
- depends_on: [TASK-003]
- status: todo

Spec: §6.

**Files:**
- Modify: `src/feature/model.rs`, `src/feature/write.rs` (frontmatter), `src/feature/ops.rs` (`update_spec_op`), `src/lineage.rs`, `src/feature/coverage.rs`, `src/feature/load.rs`, `src/mcp.rs` (`UpdateSpecArgs`, description)
- Test: `tests/feature_ops.rs`, `tests/lineage.rs`, `tests/coverage.rs`, `tests/mcp.rs`

**Interfaces — Produces:**

```rust
// feature/model.rs
pub struct SpecChange { pub at: String, pub reason: String,
    #[serde(default)] pub added: Vec<String>, #[serde(default)] pub removed: Vec<String>, #[serde(default)] pub changed: Vec<String> }
pub struct FeatureMeta { /* existing */ #[serde(default)] pub changes: Vec<SpecChange> }
pub struct ReqCoverage { /* existing */ #[serde(default)] pub changed_at: Option<String> }

// lineage.rs
/// By requirement id; `changed` = same id, different text after trimming and collapsing whitespace. Ids sorted.
pub fn diff_requirements(old: &[Requirement], new: &[Requirement]) -> (Vec<String>, Vec<String>, Vec<String>); // (added, removed, changed)
/// Latest change time per requirement id that appears in some `changed` list.
pub fn requirement_changed_at(changes: &[SpecChange]) -> BTreeMap<String, String>;

// feature/ops.rs — signature gains `reason`
pub fn update_spec_op(store: &Store, tax: &Taxonomy, paths: &Paths, feature_id: &str, spec_md: &str, reason: Option<&str>) -> Result<Feature, OpError>;
```

`update_spec_op`: the spec is **locked** when the feature folder contains `plan.md` (spec §6; not `track.confirmed`, which `set_track` can reset). When locked, a missing or blank `reason` → `OpError::Invalid`, nothing written; otherwise append a `SpecChange` (RFC 3339 time with local offset, the same helper Evidence uses) and append `confirmed: false` for each id in `changed` and `removed` that is currently confirmed. When not locked, write as today and log nothing. The existing converged → active rule stays.

`derive_coverage`: a completion counts for requirement R only if `completion.at >= changed_at[R]` (compare as parsed times); an older one makes that task `Claimed` for R. `ReqCoverage.changed_at` carries the time. `load_feature` passes `requirement_changed_at(&spec.meta.changes)`.

MCP `update_spec` gains `reason: Option<String>`; its description says a reason is required once the feature has a plan.

- [ ] **Step 1: Write the failing tests:**

```rust
// tests/lineage.rs
#[test] fn diff_classifies_added_removed_changed()
#[test] fn diff_ignores_order_and_whitespace()                 // reordered + re-indented → all three empty
#[test] fn changed_at_keeps_the_latest_time_per_requirement()
// tests/feature_ops.rs
#[test] fn spec_with_a_plan_requires_a_reason()                // None and "  " → Invalid, file unchanged
#[test] fn lock_does_not_depend_on_track_confirmation()        // plan exists, set_track(confirmed: false) → still requires a reason
#[test] fn change_is_logged_with_reason_and_ids()
#[test] fn edit_touching_no_requirement_is_logged_empty()
#[test] fn spec_without_a_plan_is_not_logged()                 // even with track.confirmed == true
#[test] fn changing_a_requirement_revokes_its_confirmation()
#[test] fn removing_a_requirement_revokes_its_confirmation()
#[test] fn changes_survive_later_updates_and_set_track()       // the list is never dropped by other writers of the frontmatter
// tests/coverage.rs
#[test] fn evidence_older_than_the_change_is_not_counted()     // Verified → Claimed, changed_at set
#[test] fn evidence_newer_than_the_change_counts()
// tests/mcp.rs
async fn update_spec_passes_the_reason_through()
```

- [ ] **Step 2:** Run those test files. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS.
- [ ] **Step 5:** Commit: `feat(feature): log spec changes and expire older evidence`.

### TASK-005: Small specs
- complexity: 4
- depends_on: [TASK-002]
- status: todo

Spec: §4.

**Files:**
- Modify: `src/feature/model.rs`, `src/feature/ops.rs` (`create_feature_op`), `src/feature/parse.rs` or `src/feature/load.rs` (warnings), `src/feature/load.rs` (`FeatureSummary.kind`), `src/mcp.rs` (`CreateFeatureArgs`, result, description)
- Test: `tests/feature_ops.rs`, `tests/feature_state.rs`, `tests/mcp.rs`

**Interfaces — Produces:**

```rust
#[serde(rename_all = "snake_case")] pub enum FeatureKind { #[default] Feature, Small }
pub struct FeatureMeta { /* existing */ #[serde(default)] pub kind: FeatureKind }
pub struct FeatureSummary { /* existing */ #[serde(default)] pub kind: FeatureKind }
// create_feature_op gains `kind: FeatureKind` (last parameter before `today`)
// CreateFeatureArgs gains `pub kind: Option<FeatureKind>`
```

For `Small`, inside the same locks as today: reject with `Invalid` when the spec has no `FR-` requirement; write `spec.md` with `status: active`, `track.proposed = []`, `track.confirmed = true`, `confirmed_at = today`, and the reason `"small spec"` for each of `clarify`, `checklist`, `analyze`; then write `plan.md` (new plan id from the project's sequence, frontmatter `feature`, title = the spec title) whose Task Breakdown holds exactly:

```markdown
### TASK-001: <spec title>
- complexity: 2
- status: todo
- covers: [<every FR and SC id of the spec, in spec order>]
```

and the other four numbered sections present but empty, so the plan passes structure validation. `requirements_checklist` is ignored for small specs. The MCP result includes the plan id.

Warnings, computed at load (not stored): `small_spec_no_scope` when a small spec has no `Out of scope` section; `small_spec_grew` when it has more than 3 requirements or its plan has more than 5 tasks.

- [ ] **Step 1: Write the failing tests:**

```rust
// tests/feature_ops.rs
#[test] fn small_spec_is_created_with_a_one_task_plan()   // plan exists, 1 task TASK-001 todo, covers == [FR-001, FR-002], title == spec title
#[test] fn small_spec_is_active_and_confirmed()           // status Active, track.confirmed, proposed empty, three reasons
#[test] fn small_spec_without_requirements_is_refused()   // Invalid, no folder left behind
#[test] fn small_spec_shares_the_feature_number_sequence()// after 001 (feature) → 002-…
#[test] fn small_spec_without_out_of_scope_warns()
#[test] fn small_spec_that_grew_warns()                   // 4 requirements → small_spec_grew; 6 tasks → small_spec_grew
#[test] fn spec_without_kind_is_a_feature()
// tests/feature_state.rs
#[test] fn small_spec_starts_at_implement()               // specify, plan, tasks Done; clarify, checklist, analyze Skipped; current == Implement
// tests/mcp.rs
async fn create_feature_small_returns_the_plan_id()
async fn small_spec_runs_start_complete_converge()        // start_task, complete_task with a passing observed check, record_converge(0) → converged
```

- [ ] **Step 2:** Run those test files. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS.
- [ ] **Step 5:** Commit: `feat(feature): small specs created in one call`.

### TASK-006: Resume brief builder
- complexity: 5
- depends_on: [TASK-003, TASK-004, TASK-005]
- status: todo

Spec: §7.1, §7.2 (`instructions`), §7.3 (handoff path).

**Files:**
- Create: `src/resume.rs`
- Modify: `src/lib.rs`
- Test: `tests/resume.rs`

**Interfaces — Produces:**

```rust
// all Serialize + TS (exported)
#[serde(rename_all = "snake_case")] pub enum WorkKind { Feature, Small, Fix, Unlinked }
pub struct OpenWork { pub id: String, pub kind: WorkKind, pub title: String, pub step: Option<Step>,
    pub done: u32, pub total: u32, pub last_activity: Option<String> }
pub struct Group { pub label: String, pub done: u32, pub total: u32 }
pub struct Position { pub group_index: u32, pub group_count: u32, pub task: String }   // group_index is 1-based
pub struct Progress { pub done: u32, pub total: u32, pub groups: Vec<Group>, pub position: Option<Position> }
pub struct InProgress { pub task: String, pub handoff_doc: Option<String> }           // "docs/handoff-TASK-015.md"
pub struct DoneTask { pub task: String, pub at: String, pub level: TaskLevel, pub note: Option<String> }
pub struct LostCommit { pub task: String, pub sha: String }
pub struct TruthCheck { pub claimed_done: Vec<String>, pub lost_commits: Vec<LostCommit>, pub open_requirements: CoverageCounts,
    pub gate_open: bool, pub flags: Vec<StepFlag>, pub spec_changed: bool }
pub struct SpecRef { pub feature_id: String, pub title: String, pub kind: FeatureKind, pub path: String, pub changes_since: Vec<SpecChange> }
pub struct WorkDetail { pub id: String, pub kind: WorkKind, pub spec: Option<SpecRef>, pub step: Option<Step>, pub progress: Progress,
    pub in_progress: Vec<InProgress>, pub last_done: Vec<DoneTask>, pub next: Vec<String>,
    pub open_fixes: Vec<String>, pub truth_check: TruthCheck }
pub struct ResumeBrief { pub project: String, pub open: Vec<OpenWork>, pub selected: Option<WorkDetail>, pub instructions: Vec<String> }

/// `id`: a feature id or plan id; None selects the only open item, if exactly one.
/// `cwd`: repository to re-check commits in (None = `lost_commits` empty).
pub fn build_resume(store: &Store, paths: &Paths, project: &str, id: Option<&str>, cwd: Option<&Path>) -> Result<ResumeBrief, OpError>;

```

Rules (all from §7.1):

- Open work: open fix plans (as defined in TASK-003), and features / small specs whose status is not `converged` **and** that have no open fix plan (the fix plan stands for them). Unlinked plans are never listed. Sorted by `last_activity` descending (latest completion time across the item's evidence, else its `created`), ties by id.
- For a feature id or small spec: detail from its main plan, `open_fixes` = ids of its open fix plans. For an unlinked plan id: `kind: Unlinked`, `spec: None`, `step: None`, coverage counts all zero. For a fix plan id: `kind: Fix`, `spec` = the target feature, `progress` / `next` / `in_progress` from the fix plan, `step: None`, and `truth_check.open_requirements` counting only the fixed requirements.
- Groups: tasks grouped by `story` in order of first appearance; tasks without `story` form the group `"—"`. `position` = the first task in plan order that is not `done`, with its group's 1-based index; `None` when every task is done.
- `next`: `todo` tasks whose every `depends_on` names a `done` task of the same plan, in plan order. A dependency on an unknown task, or a task in a cycle, is never in `next`.
- `last_done`: the 3 latest completions of tasks currently `done`, newest first.
- `handoff_doc`: set when the feature has a doc at `docs/handoff-<task id>.md`.
- `lost_commits`: for the 20 most recent commit entries with `verified: true`, call `verify_commit(cwd, sha)`; list those now unverified.
- `spec_changed`: some `SpecChange.at` is later than the item's latest completion (or any change exists when there is no completion); `changes_since` lists them.
- An unknown `id` → `OpError::NotFound`. A project with no open work → `open: []`, `selected: None`.
- `instructions`: fixed English sentences chosen by state, in this order, each included only when it applies: more than one open item and none selected → ask the user which to continue; re-read the spec with `get_feature` before working; `open_fixes` non-empty → continue that fix plan first (call `resume` with its id); `spec_changed` → read the listed changes and check the current task still matches; each `claimed_done` task → run its check and complete it again with evidence; `lost_commits` non-empty → those commits are gone, re-verify the work; `in_progress` non-empty → continue that task first (read the handoff note if present, it is the agent's own note, not verified fact); otherwise start `next[0]`; no `next` and all tasks done → run converge.

- [ ] **Step 1: Write the failing tests** in `tests/resume.rs`:

```rust
#[test] fn lists_open_work_most_recent_first()             // feature (activity today), small spec, fix plan; converged feature absent
#[test] fn single_open_item_is_selected_automatically()
#[test] fn several_open_items_select_none_and_say_to_ask() // instructions[0] contains "which"
#[test] fn position_reports_group_and_first_open_task()    // stories US1(2/2) US2(1/3) → groups == [..], position == {2, 2, "TASK-004"}
#[test] fn plan_without_stories_has_one_group()
#[test] fn next_lists_only_tasks_whose_dependencies_are_done()
#[test] fn unknown_dependency_and_cycles_never_block_the_brief()
#[test] fn last_done_has_three_newest_with_levels()
#[test] fn handoff_note_is_returned_as_a_path()
#[test] fn truth_check_lists_claimed_done()
#[test] fn lost_commit_is_reported()                       // temp repo: verified commit, then `git reset --hard HEAD~1 && git gc --prune=now` equivalent → listed
#[test] fn no_cwd_means_no_lost_commits()
#[test] fn spec_change_after_last_completion_is_flagged()
#[test] fn fix_plan_brief_points_at_the_target_spec()      // kind Fix, spec.feature_id == target, open_requirements counts only fixed ones
#[test] fn fix_plan_whose_feature_is_gone_is_still_listed()// listed in `open`; selecting it → NotFound with a clear message
#[test] fn unknown_id_is_not_found()
#[test] fn brief_is_the_same_after_deleting_the_database() // rebuild index from files → equal brief
#[test] fn feature_with_an_open_fix_is_not_listed_twice()  // only the fix plan in `open`; resume(feature id).open_fixes == [plan id]
#[test] fn feature_reappears_once_its_fix_is_done()        // listed again, instructions say to run converge
#[test] fn unlinked_plan_is_resumable_by_id_but_not_listed()
```

- [ ] **Step 2:** Run `cargo test --test resume`. Expected: FAIL to compile.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS.
- [ ] **Step 5:** Commit: `feat(resume): derive where the work stands from files and evidence`.

### TASK-007: `resume` over MCP, CLI and REST
- complexity: 3
- depends_on: [TASK-006]
- status: todo

Spec: §7.2, §8 (API).

**Files:**
- Modify: `src/mcp.rs`, `src/main.rs`, `src/server/routes.rs`
- Test: `tests/mcp.rs`, `tests/cli.rs`, `tests/api.rs`

**Interfaces — Produces:**

- MCP tool `resume` with `ResumeArgs { id: Option<String>, project: Option<String> }` → `ResumeBrief` (project defaults as for the other tools; `cwd` = the server's working directory). Description: call it first when the user asks to continue, or when a session starts in a project with open work.
- CLI `plan-atlas resume [ID] [--project <name>] [--json]`: `--json` prints the brief as JSON; otherwise a plain-text rendering with the open list, the position line (`Group 3/5 · TASK-015 · 14/32 tasks`), the truth-check items and the numbered instructions. Project defaults to the current repository's name. Exit code 0 also when nothing is open (prints "No open work").
- REST `GET /api/resume?project=<name>&id=<id>` → `ResumeBrief` built with `cwd = None`. Missing `project` → 400; unknown `id` → 404.
- REST additions of §8: `GET /api/features/{id}` already carries `feature.fix_plans` and `feature.meta.changes` / `kind`; feature list items carry `kind`; `GET /api/plans/{id}` and plan list items carry `fixes`.

- [ ] **Step 1: Write the failing tests:**

```rust
// tests/mcp.rs
async fn tool_list_has_19_tools_including_resume()
async fn resume_tool_returns_the_brief_for_the_default_project()
// tests/cli.rs
#[test] fn resume_prints_position_and_instructions()
#[test] fn resume_json_is_valid_json_with_open_and_instructions()
#[test] fn resume_outside_a_repository_reports_no_lost_commits_and_exits_zero()
#[test] fn resume_with_nothing_open_says_so()
// tests/api.rs
async fn resume_route_returns_open_work()
async fn resume_route_requires_project()        // 400
async fn resume_route_unknown_id_is_404()
async fn plan_list_and_detail_carry_fixes()
async fn feature_list_carries_kind()
```

- [ ] **Step 2:** Run `cargo test --test mcp --test cli --test api`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS.
- [ ] **Step 5:** Commit: `feat: resume over MCP, the CLI and the API`.

### TASK-008: Web — lineage
- complexity: 3
- depends_on: [TASK-007]
- status: todo

Spec: §8 (Coverage, Spec tab, plan page, labels).

**Files:**
- Modify: `web/src/components/CoverageView.svelte` (+ test), `web/src/lib/coverage.ts` (+ test), `web/src/components/SpecView.svelte`, `web/src/pages/Plan.svelte`, `web/src/components/PlanCard.svelte` (+ test), `web/src/components/FeatureCard.svelte` (+ test), `web/src/pages/Feature.svelte`, locales
- Create: `web/src/components/SpecChanges.svelte` (+ test), `web/src/components/FixBanner.svelte` (+ test)

- Coverage row: for each id in `cov.fix_plans`, a link to that plan; the text "being fixed" when that fix plan still has an open task (from `feature.fix_plans`), and "changed on <date>" when `cov.changed_at` is set. The Confirm button is disabled, with a hint, while the requirement has an open fix plan.
- Spec tab: `SpecChanges` lists `feature.meta.changes` newest first (time, reason, added / removed / changed ids); renders nothing when the list is empty.
- Plan page: `FixBanner` for a plan with `fixes` ("Fixes FEAT-shop-003 / FR-002", linking to the feature's Coverage tab with that requirement highlighted); the label "No spec" for a plan with neither `feature` nor `fixes`.
- Cards: `FeatureCard` shows the label "Small spec" for `kind: 'small'`; `PlanCard` shows "Fix" or "No spec".

- [ ] **Step 1: Write the failing tests:**

```ts
// CoverageView.test.ts
it('links the fix plans of a requirement and marks open ones as being fixed')
it('shows when a requirement changed')
it('disables Confirm while a fix plan is open')
// SpecChanges.test.ts
it('lists changes newest first with reason and ids')
it('renders nothing without changes')
// FixBanner.test.ts
it('names the feature and requirement the plan fixes')
// PlanCard.test.ts / FeatureCard.test.ts
it('labels a fix plan and an unlinked plan')
it('labels a small spec')
```

- [ ] **Step 2:** Run `cd web && npm test`. Expected: the new tests FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cd web && npm run check && npm test && npm run build && npm run size`. Expected: PASS, size ≤ 200 KB.
- [ ] **Step 5:** Commit: `feat(web): show how plans, fixes and spec changes relate`.

### TASK-009: Web — resume
- complexity: 3
- depends_on: [TASK-007]
- status: todo

Spec: §8 (sketches), §7.2.

**Files:**
- Create: `web/src/components/ResumeBanner.svelte` (+ test), `web/src/components/OpenWork.svelte` (+ test), `web/src/lib/resume.ts` (+ test)
- Modify: `web/src/pages/Feature.svelte`, the project page that lists a project's features and plans, locales

**Interfaces — Produces:**

```ts
// resume.ts
/** "Group 3/5 · TASK-015 · 14/32 tasks"; without groups: "TASK-015 · 14/32 tasks"; all done: "32/32 tasks". */
export function positionLine(p: Progress, t: Translate): string;
/** Short reminders from truth_check, most important first; [] when nothing needs checking. */
export function truthLines(c: TruthCheck, t: Translate): string[];
/** The sentence copied to the clipboard, in the UI language, e.g. "Continue FEAT-shop-003 in Plan Atlas". */
export function resumePrompt(id: string, t: Translate): string;
```

- `ResumeBanner` (props `{ detail: WorkDetail }`): shown above the tabs of a feature that is not converged; the position line, the truth lines, a link to the open fix plan when `open_fixes` is not empty, and a "Copy prompt" button that writes `resumePrompt(id)` to the clipboard and shows a toast. Data from `GET /api/resume?project=…&id=…`, refetched on the page's existing data-change signal.
- `OpenWork` (props `{ items: OpenWork[] }`): on the project page, the block "In progress" with one row per item (id or number, title, kind label, step, done/total, link); hidden when empty. Below the project's lists, a group "No spec (n)" for unlinked plans.

- [ ] **Step 1: Write the failing tests:**

```ts
// resume.test.ts
it('builds the position line with and without groups')
it('orders truth lines: lost commits, spec changed, claimed done')
it('builds the prompt with the id')
// ResumeBanner.test.ts
it('shows position and what to re-check')
it('copies the prompt to the clipboard')
// OpenWork.test.ts
it('lists open work with kind labels and progress')
it('renders nothing when there is no open work')
```

- [ ] **Step 2:** Run `cd web && npm test`. Expected: the new tests FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cd web && npm run check && npm test && npm run build && npm run size`. Expected: PASS.
- [ ] **Step 5:** Commit: `feat(web): resume banner and in-progress list`.

### TASK-010: Skills
- complexity: 2
- depends_on: [TASK-002, TASK-005, TASK-007]
- status: todo

Spec: §3, §4.2, §7.2, §7.3, §9.

**Files:**
- Modify: `assets/skill/SKILL.md.tmpl`, `assets/skills/atlas-specify/SKILL.md`, `assets/skills/atlas-implement/SKILL.md`, `assets/skills/atlas-converge/SKILL.md`, `assets/skills/atlas-checklist/SKILL.md`, `assets/skills/atlas-analyze/SKILL.md`
- Test: `tests/setup.rs`, `tests/assets.rs`

- `plan-atlas`: replace "Feature or plain plan?" with the three-path table of §3, including: search for a matching requirement first (`list_features`, `search_plans`), state the proposal ("this matches FEAT-…/FR-…" or "no requirement matches, I'll write a small spec") and get the user's yes before creating anything; `create_plan` without a link is refused. New section "Continuing work": on "continue" / "resume" / "làm tiếp", or at the start of a session in a project with open work when the request names no specific work, call `mcp__plan-atlas__resume` before anything else and follow its `instructions`; with several open items and no choice from the user, ask. Tool list updated to 19; plan-mode rule: after approval, pick a path, then register.
- `atlas-specify`: the small-spec template of §4.1, when to use it, show it to the user and get agreement before `create_feature` with `kind: "small"`; after that go straight to `start_task`.
- `atlas-implement`: before each task, read the exact text of the requirements in its `covers` from the spec (`get_feature`), do not work from memory; when stopping with a task still `in_progress`, write `docs/handoff-<task-id>.md` with `write_doc` (`task_id` set): done, remaining, uncertain.
- `atlas-converge`: after a fix plan is finished, run converge for the feature it fixes; `update_spec` on a spec that already has a plan needs `reason` (this also applies to `atlas-checklist` and `atlas-analyze` when they correct the spec: add one line to each).

- [ ] **Step 1:** Add tests: `orchestrator_skill_describes_three_paths_and_resume` (contains `kind: "small"`, `fixes`, `mcp__plan-atlas__resume`), `specify_skill_has_the_small_spec_template` (contains `## Out of scope`), `implement_skill_mentions_handoff_notes`; the skill-count test still expects 10.
- [ ] **Step 2:** Run `cargo test --test setup --test assets`. Expected: new tests FAIL.
- [ ] **Step 3:** Write the content.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS.
- [ ] **Step 5:** Commit: `docs(skills): spec-first routing, small specs and resume`.

### TASK-011: README, site and changelog
- complexity: 3
- depends_on: [TASK-008, TASK-009, TASK-010]
- status: todo

Spec: §9, §1 (positioning).

**Files:**
- Modify: `README.md`, `README.vi.md`, `site/index.html` (and `site/` assets it needs), `CHANGELOG.md`, `docs/images/` if screenshots are retaken

Rewrite, in English and Vietnamese, describing only what now works:

- Opening and Features: the combined positioning of §1 — everything an agent does traces back to a requirement in a spec, and carries evidence. The two principles, stated plainly.
- "The workflow it applies": the three entry paths (table), the small-spec flow in four calls, the bug loop (requirement drops → fix → verified → converge again), continuing across sessions (`resume`), the spec change log.
- Reference sections: 19 MCP tools with `resume` listed; commands table with `plan-atlas resume`; plan format with `fixes`; spec format with `kind` and `changes`; "what setup installs" unchanged in count of skills (10) and hooks (6).
- Site: the same story on the landing page, in the page's existing structure and style; no new scripts or fonts.
- CHANGELOG `[Unreleased]`: Added (small specs, fix plans, spec change log, resume tool / CLI / API, web lineage and resume); Changed, marked as behavior changes: `create_plan` refuses plans without `feature_id` or `fixes`; `update_spec` requires `reason` once the feature has a plan; a requirement with an open fix plan or a later text change is no longer `verified`.

Propose the opening wording in the PR description for the user to approve; do not invent features, numbers or comparisons that the code does not support.

- [ ] **Step 1:** Extend `tests/assets.rs` (or the test that checks the embedded site) only if it asserts on content that changes; otherwise no new test.
- [ ] **Step 2:** Write the content.
- [ ] **Step 3:** Run `cargo test` and open `site/index.html` in the pre-installed Chromium at desktop and phone widths; check it renders without console errors. Expected: PASS, no errors.
- [ ] **Step 4:** Commit: `docs: spec-first positioning, small specs, fix plans and resume`.

### TASK-012: Whole-feature verification
- complexity: 2
- depends_on: [TASK-011]
- status: todo

Spec: §2 "Thất bại nếu", §10, §11.

- [ ] **Step 1:** Run every CI gate from Global Constraints. Expected: all green.
- [ ] **Step 2:** Run `scripts/bench-memory.sh`. Expected: idle RSS ≤ 40 MB, binary ≤ 20 MB.
- [ ] **Step 3:** Add `tests/compat.rs::stores_from_earlier_versions_load`: a store holding a flat unlinked plan, a feature without `kind` / `changes`, and Evidence-era evidence files → full scan succeeds, no errors, the unlinked plan is updatable, the feature is `kind: feature`.
- [ ] **Step 4:** End-to-end by hand with `PLAN_ATLAS_HOME=$(mktemp -d)` through the MCP server: (a) `create_plan` with no link is refused; (b) a small spec is created, worked and converged in four calls; (c) a fix plan against a verified requirement drops it to `planned`, completing it with a passing check restores `verified`, `record_converge` on the origin converges it again; (d) `update_spec` on a spec that has a plan without `reason` is refused, with a reason it is logged and the changed requirement is `claimed`; (e) `plan-atlas resume` in the middle of a multi-story plan prints the right group and task. Note each result in the PR description.
- [ ] **Step 5:** Walk the spec section by section and tick each requirement against the code; list anything missing or different under "Plan deviations". Name the test guarding each "Thất bại nếu" line.
- [ ] **Step 6:** Commit: `test: stores from earlier versions still load`.

## 05. Risks & Rollback

- **`create_plan` now refuses unlinked plans.** A behavior change for anyone scripting the MCP server and for sessions still holding the old skill text; the refusal message tells the agent what to do, skills refresh at launch, and imports are unaffected. Called out in the CHANGELOG.
- **More ceremony for small work.** Bounded by design: one tool call and one user yes (§2). If testing shows more, stop and ask.
- **Evidence names may differ from this plan.** Handled by the name check before TASK-001.
- **Resume re-verifies commits.** Bounded to 20 commits with the 2 second timeout per git call that `verify_commit` already has.
- **Rollback:** additive on disk. An older binary reads specs and plans with the extra frontmatter keys (`kind`, `changes`, `fixes`) as unknown keys and refuses a v6 database: delete the SQLite index file under `~/.plan-atlas` to rebuild it. Small-spec folders are ordinary feature folders; fix plans are ordinary flat plans.
