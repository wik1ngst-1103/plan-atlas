---
title: Spec-driven workflow (spec → plan → task → implement → converge)
tags: [type/feature, domain/backend, domain/frontend, type/docs]
related:
  - { to: PLAN-plan-atlas-001, type: extends }
---

# Spec-driven Workflow Implementation Plan

## 01. Overview

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Call `mcp__plan-atlas__start_task` / `complete_task` around each task.

**Goal:** Plan Atlas stores and drives spec-kit-style features (spec → plan → tasks → implement → converge, with optional clarify/checklist/analyze), shows a Flow map per feature, and lets people tick checklists and confirm the track on the web.

**Architecture:** A feature is a folder `plans/<project>/<NNN-name>/` holding `spec.md`, one `plan.md` (existing Plan Atlas format plus `story`/`covers`/`converge`/`gap` task fields), checklists and docs. A new `src/feature/` module classifies, parses and derives step state purely from files; SQLite keeps a `features` table (JSON aggregate) as an index. New MCP tools and REST routes write through shared ops under the feature-dir lock; the Svelte app adds a Feature page with Flow / Spec / Plan / Checklist / Docs tabs. Setup installs the orchestrator skill plus nine `atlas-*` step skills.

**Tech Stack:** Rust (axum, rusqlite, rmcp, serde_yaml_ng, ts-rs, blake3), Svelte 5 + Vite + TypeScript, vitest.

**Spec:** `docs/superpowers/specs/2026-12-02-spec-driven-workflow-design.md` — read it before any task; section numbers below (§N) refer to it.

### Global Constraints

- RAM idle ≤ 40 MB with 1,000 plans (`scripts/bench-memory.sh`); JS gzip ≤ 200 KB (`npm run size`); binary ≤ 20 MB.
- No new npm or cargo dependencies (Flow map is hand-drawn SVG like the existing Flow tab).
- Old plans: ids, paths and content unchanged. Nothing is ever written to a project repo.
- Hook unchanged: always exit 0 within 200 ms, no stdout.
- Server security unchanged: 127.0.0.1 only, Host check, writes require header `X-Plan-Atlas: 1`, no CORS.
- Every new UI string exists in both `web/src/locales/en.json` and `vi.json`.
- Rust types shown in the web are exported with `#[ts(export, export_to = "../web/src/lib/generated/")]`.
- Markdown files are the source of truth; SQLite is rebuildable. All writes: `write_atomic` while holding `lock_dir(<feature dir>)` (or project dir for numbering/constitution).
- Feature dir name regex: `^\d{3}-[a-z0-9]+(-[a-z0-9]+)*$`; it is a feature dir only if it contains `spec.md`.
- CI gates: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cd web && npm run check && npm test && npm run build && npm run size`.

### Review Focus

1. A folder named `003-x/` **without** `spec.md` → its `.md` files stay plans exactly as today (pinned in TASK-002).
2. A hand-edited `spec.md` with broken or missing frontmatter → the feature is still indexed with a warning; `update_spec` never drops `track`/`converge`/`confirmed_at` (pinned in TASK-003, TASK-008).
3. Checklist lines inside fenced code blocks or with CRLF endings → toggling `CHK00N` changes only the real line and keeps line endings (pinned in TASK-005).
4. `write_doc` with `../plan.md`, `/etc/x.md`, `docs/../spec.md`, `docs/a.txt`, `plan.md` → rejected as invalid (pinned in TASK-008).
5. Web tick and Claude `write_checklist` on the same file in sequence → both changes survive (lock + re-read; pinned in TASK-008).

## 02. Requirements & Scope

In scope: everything in spec §2 "Mục tiêu" — feature folders, parsers, derived step state (§5 incl. the post-review rules), MCP tools (§6), skills (§7), REST + web (§8), search for specs/docs, README en/vi and `site/` (§9).

Out of scope (spec §2 "Không làm"): copies in project repos, back-filling specs for old plans, answering clarify on the web, editing spec/plan text on the web, features on the Map page, a separate `tasks.md`.

Small work (bug fix, config, dependency bump, cleanup) keeps using plain `create_plan` (§5 "Khi nào dùng quy trình tính năng"). The old skill rule "also write the plan into the repo" is removed for all plans.

## 03. Technical Analysis

### Current Architecture

- `src/index.rs::is_plan_file` treats every visible `.md` under `plans/` as a plan; `full_scan` / `watch` call `index_file` → `parse_plan` → `Store::upsert_plan`.
- `src/plan/parse.rs::build_task` reads `- key: value` meta lines (`complexity`, `model`, `effort`, `status`, `depends_on`, `tags`); unknown keys are ignored.
- `src/ops.rs` has `valid_id`, `safe_plan_path`, `lock_dir`, `set_task_status_op` (shared by MCP and REST).
- `src/mcp.rs` tools: list/search/get plan, get_taxonomy, create/update plan, start/complete task. `known_plan_ids` reads only the flat project dir.
- Schema version 2 (`schema.sql` + `schema_v2.sql`), FTS table `search_fts(kind, ref, title, body)`.
- `src/setup.rs` writes one skill `~/.claude/skills/plan-atlas/SKILL.md` from `assets/skill/SKILL.md.tmpl`.
- Web: hash router (`web/src/lib/router.ts`), pages Home/Project/Plan/Board/Map, Drawer panel, FlowView (tasks DAG).

### Existing Problems

- No notion of spec, checklist, doc or feature; every `.md` in a subfolder would be indexed as a plan.
- No way to show where a feature is in the workflow.

### Proposed Architecture

```
src/feature/
  mod.rs        pub use of everything below
  model.rs      FeatureMeta, Track, ConvergeRound, Spec, Story, Requirement, Checklist,
                ChecklistItem, Doc, Step, OptStep, StepState, StepFlag, StepView, Feature
  layout.rs     FileKind, classify(), is_feature_dir_name(), feature_dir_of()
  parse.rs      parse_spec(), parse_checklist(), parse_doc()
  state.rs      tasks_hash(), derive_steps()
  write.rs      spec frontmatter helpers, next_feature_number(), checklist toggle/append
  load.rs       load_feature(dir) -> Feature  (reads files, calls parse + derive)
  ops.rs        create_feature_op, update_spec_op, set_track_op, write_doc_op,
                write_checklist_op, set_checklist_item_op, record_converge_op,
                get/update_constitution_op, safe_feature_dir()
src/store/schema_v3.sql, src/store/features.rs
assets/skills/<name>/SKILL.md(.tmpl)   10 skills
web/src/lib/featureFlow.ts, components/FeatureFlow.svelte, ChecklistView.svelte,
  TrackBanner.svelte, FeatureCard.svelte, DocTree.svelte, pages/Feature.svelte
```

## 04. Task Breakdown

### TASK-001: Task and plan model fields for features
- complexity: 2
- model: sonnet
- effort: low
- depends_on: []
- status: todo
- tags: [domain/backend]

**Files:** Modify `src/plan/model.rs`, `src/plan/parse.rs` (`parse_frontmatter`, `build_task`, `parse_plan`); Test `tests/plan_parse.rs`.

**Interfaces — Produces:**
- `Task` gains `story: Option<String>`, `covers: Vec<String>`, `converge: Option<u32>`, `gap: Option<Gap>`.
- `#[serde(rename_all = "snake_case")] pub enum Gap { Missing, Partial, Contradicts, Unrequested }` (ts-exported).
- `Plan` gains `feature: Option<String>` (frontmatter key `feature`).

- [ ] **Step 1: Failing tests** in `tests/plan_parse.rs`:
  - `task_feature_fields_parse`: a task with `- story: US1`, `- covers: [FR-003, SC-001]`, `- converge: 2`, `- gap: partial` → `story == Some("US1")`, `covers == ["FR-003","SC-001"]`, `converge == Some(2)`, `gap == Some(Gap::Partial)`, no warnings.
  - `task_bad_gap_warns`: `- gap: nope` → one `invalid_task_metadata` warning, `gap == None`.
  - `plan_feature_frontmatter`: frontmatter `feature: 003-product-reviews` → `plan.feature == Some("003-product-reviews")`; absent → `None`.
- [ ] **Step 2:** `cargo test --test plan_parse` → FAIL (fields missing).
- [ ] **Step 3:** Add fields and parsing (`converge` must parse as `u32 ≥ 1`, else warning). Update every `Task { .. }` / `Plan { .. }` literal in src and tests (compiler will list them).
- [ ] **Step 4:** `cargo test` → PASS; `cargo clippy --all-targets -- -D warnings` clean.
- [ ] **Step 5:** Commit `feat(plan): story/covers/converge/gap task fields and plan feature`.

### TASK-002: Feature folder layout and file classification
- complexity: 3
- model: sonnet
- effort: medium
- depends_on: []
- status: todo
- tags: [domain/backend]

**Files:** Create `src/feature/mod.rs`, `src/feature/layout.rs`; Modify `src/lib.rs` (`pub mod feature;`), `src/index.rs` (`is_plan_file` → uses `classify`); Test `tests/feature_layout.rs`.

**Interfaces — Produces:**
```rust
pub enum FileKind { Plan, Constitution, Spec, Checklist, Doc }
/// `root` = paths.plans. None for non-.md, hidden, or outside root.
pub fn classify(root: &Path, path: &Path) -> Option<FileKind>;
pub fn is_feature_dir_name(name: &str) -> bool;
/// The feature dir containing `path` (a dir directly under a project dir whose
/// name matches and which contains spec.md), if any.
pub fn feature_dir_of(root: &Path, path: &Path) -> Option<PathBuf>;
```
Rules (spec §4.2): `<p>/constitution.md` → Constitution; `<p>/*.md` → Plan; in a feature dir: `spec.md` → Spec, `plan.md` → Plan, `checklists/*.md` → Checklist, any other `.md` at any depth → Doc; `.md` in a non-feature subfolder → Plan (unchanged); `unsorted/` → Plan.

- [ ] **Step 1: Failing tests** `classify_table` (one assert per rule above), `numbered_dir_without_spec_stays_plans` (Review Focus 1: `p/003-x/a.md` with no `spec.md` → `Plan`), `is_feature_dir_name` (`"003-product-reviews"` true; `"03-x"`, `"003_x"`, `"003-"`, `"003-Ab"` false).
- [ ] **Step 2:** `cargo test --test feature_layout` → FAIL.
- [ ] **Step 3:** Implement; `index.rs::is_plan_file` returns `classify(..) == Some(FileKind::Plan)`. Keep the existing `watched_paths_match_canonical_root` test passing.
- [ ] **Step 4:** `cargo test` → PASS (all existing index/import tests unchanged).
- [ ] **Step 5:** Commit `feat(feature): classify files in feature folders`.

### TASK-003: Feature model and parsers (spec, checklist, doc)
- complexity: 3
- model: sonnet
- effort: medium
- depends_on: [TASK-002]
- status: todo
- tags: [domain/backend]

**Files:** Create `src/feature/model.rs`, `src/feature/parse.rs`; Test `tests/feature_parse.rs`.

**Interfaces — Produces** (all `Serialize, Deserialize, TS`-exported unless noted):
```rust
pub enum FeatureStatus { Draft, Active, Converged }            // snake_case
pub enum OptStep { Clarify, Checklist, Analyze }                // snake_case
pub enum Step { Specify, Clarify, Plan, Checklist, Tasks, Analyze, Implement, Converge }
pub struct Track { proposed: Vec<OptStep>, reasons: BTreeMap<String,String>,
                   confirmed: bool, confirmed_at: Option<String> }   // all #[serde(default)]
pub struct ConvergeRound { round: u32, gaps: u32, at: String }
pub struct FeatureMeta { id, project, feature, title: String, status: FeatureStatus,
                         created: Option<String>, track: Track, converge: Vec<ConvergeRound> }
pub struct Story { id: String /* "US1" */, title: String, priority: Option<String> /* "P1" */ }
pub struct Requirement { id: String /* FR-003 | SC-001 */, text: String }
pub struct Spec { meta: FeatureMeta, stories: Vec<Story>, requirements: Vec<Requirement>,
                  needs_clarification: u32, has_clarifications: bool,
                  sections: Vec<Section>, warnings: Vec<Warning> }
pub struct ChecklistItem { id: String /* CHK001 */, text: String, checked: bool, refs: Vec<String> }
pub struct Checklist { domain: String, title: String, items: Vec<ChecklistItem> }
pub struct Doc { path: String /* relative to feature dir, '/' separators */, title: String,
                 task: Option<String>, step: Option<Step>, tasks_hash: Option<String>,
                 sections: Vec<Section> }
pub fn parse_spec(bytes: &[u8], dir: &Path) -> Spec;
pub fn parse_checklist(bytes: &[u8], domain: &str) -> Checklist;
pub fn parse_doc(bytes: &[u8], rel: &str) -> Doc;
```
Parsing rules: stories from `### User Story <n> - <title> (Priority: P<k>)` → `US<n>`; requirements from lines containing `**FR-###**:` or `**SC-###**:`; `needs_clarification` = count of `[NEEDS CLARIFICATION`; `has_clarifications` = a `## Clarifications` heading. Checklist item regex `^\s*- \[( |x|X)\] (CHK\d{3}) (.*)$`, `refs` = comma-separated content of the trailing `[...]`, skipping lines inside ``` fences. Missing/invalid spec frontmatter → defaults from dir name (`feature` = dir name, `id` = `FEAT-<project>-<NNN>`, project = parent dir name, title = H1 minus `Feature Specification: ` prefix) plus warning `missing_frontmatter` / `invalid_frontmatter`. Reuse `plan::parse` heading/section helpers (make `split_frontmatter`, `scan_headings`, `build_sections` `pub(crate)`).

- [ ] **Step 1: Failing tests:** `spec_extracts_ids` (fixture spec with US1 P1, US2 P2, FR-001..003, SC-001, 2× NEEDS CLARIFICATION, `## Clarifications` → exact vectors/counts), `spec_without_frontmatter_defaults` (Review Focus 2: dir `shop/003-product-reviews` → `id == "FEAT-shop-003"`, warning code `missing_frontmatter`), `spec_track_roundtrip` (frontmatter with track/converge parses into the structs), `checklist_items` (checked/unchecked/`[X]`, refs `["Clarity","Spec §FR-004"]`, item inside a fence ignored), `doc_frontmatter` (`task: TASK-009`, `step: implement`, title from frontmatter else H1 else file stem).
- [ ] **Step 2:** `cargo test --test feature_parse` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit `feat(feature): spec, checklist and doc parsers`.

### TASK-004: Step-state derivation
- complexity: 4
- model: opus
- effort: medium
- depends_on: [TASK-001, TASK-003]
- status: todo
- tags: [domain/backend]

**Files:** Create `src/feature/state.rs`; Test `tests/feature_state.rs`.

**Interfaces — Produces:**
```rust
pub enum StepState { Skipped, Todo, Active, Done }               // snake_case, TS
pub enum StepFlag { ChecklistPending, ClarifyPending, AnalysisStale, ProposalPending }
pub struct StepView { step: Step, state: StepState, enabled: bool,
                      reason: Option<String>, flags: Vec<StepFlag> }
/// blake3 hex of the task set: for each task in order "id|name|depends_on,..|covers,..\n"; status excluded.
pub fn tasks_hash(plan: &Plan) -> String;
pub struct Derived { steps: Vec<StepView> /* always 8, in Step order */, current: Option<Step>,
                     gate_open: bool /* every checklist incl. requirements.md fully ticked */ }
pub fn derive(spec: &Spec, plan: Option<&Plan>, checklists: &[Checklist], docs: &[Doc]) -> Derived;
```
Rules: exactly spec §5 tables plus the "Chi tiết các quy tắc" bullets. `enabled` for clarify/checklist/analyze = in `track.proposed`; otherwise `state = Skipped`, `reason = track.reasons[step]`. Specify done ⇔ `confirmed_at.is_some()`. `ProposalPending` on Specify when `!confirmed && confirmed_at.is_some()`. Checklist step ignores `requirements.md`; enabled with zero domain checklists → `Todo`. Analyze done ⇔ doc `analysis.md` exists; `AnalysisStale` when its `tasks_hash` ≠ `tasks_hash(plan)`. Implement counts all tasks incl. converge tasks. Converge done ⇔ last round `gaps == 0`; Active ⇔ ≥1 round and last gaps > 0. Current = furthest enabled step with state Active/Done; if Done, the next enabled step (none after Converge done → `Some(Converge)`); exception: last converge round has gaps and some task not done → `Implement`. Earlier unfinished clarify/checklist get `ClarifyPending`/`ChecklistPending` flags instead of being current.

- [ ] **Step 1: Failing tests** (build `Spec`/`Plan` values in code with small helpers):
  - `fresh_spec_unconfirmed` → Specify Active, current Specify, optional steps Skipped.
  - `short_track_mid_implement` → confirmed, plan with 3 tasks (1 done) → Plan/Tasks Done, Implement Active, current Implement.
  - `checklist_enabled_none_written` → Checklist Todo.
  - `checklist_unticked_while_implementing` → current Implement, Checklist has `ChecklistPending`, `gate_open == false`.
  - `requirements_checklist_ignored_by_step_but_counts_for_gate`.
  - `analysis_stale_after_task_added` → Analyze Done + `AnalysisStale`; hash unchanged by a status change.
  - `converge_gaps_sends_back_to_implement` → rounds `[{1,4}]`, converge tasks not done → current Implement, Converge Active.
  - `converged` → last round gaps 0, all tasks done → Converge Done, current Converge.
  - `reproposal_keeps_specify_done` → `confirmed=false`, `confirmed_at=Some` → Specify Done + `ProposalPending`.
  - `all_tasks_done_no_rounds` → current Converge (Todo).
- [ ] **Step 2:** `cargo test --test feature_state` → FAIL.
- [ ] **Step 3:** Implement `derive` and `tasks_hash`.
- [ ] **Step 4:** `cargo test --test feature_state` → PASS.
- [ ] **Step 5:** Commit `feat(feature): derive workflow step state from files`.

### TASK-005: Feature writers (frontmatter, numbering, checklist edits)
- complexity: 3
- model: sonnet
- effort: medium
- depends_on: [TASK-003]
- status: todo
- tags: [domain/backend]

**Files:** Create `src/feature/write.rs`; Test `tests/feature_write.rs`.

**Interfaces — Produces:**
```rust
/// Replace server-managed keys (id, project, feature, created, status, track, converge)
/// in `md`'s frontmatter with `meta`; keep `title` from md if present; keep other keys.
pub fn with_spec_frontmatter(md: &str, meta: &FeatureMeta) -> Result<String, String>;
/// Max NNN among feature dirs in `project_dir` + 1 (1 if none).
pub fn next_feature_number(project_dir: &Path) -> u32;
/// "003-product-reviews" from (3, short_name or slugify(title) truncated to 4 words).
pub fn feature_dir_name(n: u32, short_name: &str) -> String;
pub enum ChecklistError { ItemNotFound(String) }
/// Rewrite only the `[ ]`/`[x]` of the CHK line; preserve CRLF; skip fenced blocks.
pub fn set_checklist_item(bytes: &[u8], chk: &str, checked: bool) -> Result<Vec<u8>, ChecklistError>;
/// Append items of `new_md` (its `- [ ] CHKxxx` lines and `## ` headings) to `existing`,
/// renumbering new items to continue after the existing max CHK; existing lines untouched.
/// `existing = None` → `new_md` renumbered from CHK001.
pub fn append_checklist(existing: Option<&str>, new_md: &str) -> String;
```
- [ ] **Step 1: Failing tests:** `toggle_only_real_line` (Review Focus 3: fenced `- [ ] CHK001` stays; real one becomes `[x]`; CRLF preserved byte-for-byte elsewhere), `toggle_unknown_errors`, `append_continues_numbering` (existing CHK001–002 + new CHK001–002 → new become CHK003–004, old text identical), `frontmatter_keeps_track` (existing track/converge in meta survive a body-only update), `next_number_skips_non_features` (dirs `001-a/spec.md`, `007-b/spec.md`, `009-c/` without spec → 8), `dir_name` (`(3,"Product reviews for shop now")` → `003-product-reviews-for-shop`).
- [ ] **Step 2:** `cargo test --test feature_write` → FAIL.
- [ ] **Step 3:** Implement (reuse `plan::write::is_fence`-style logic; make helpers `pub(crate)` rather than duplicating).
- [ ] **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(feature): spec frontmatter, numbering and checklist writers`.

### TASK-006: Store schema v3 for features and search
- complexity: 4
- model: opus
- effort: medium
- depends_on: [TASK-004]
- status: todo
- tags: [domain/data]

**Files:** Create `src/store/schema_v3.sql`, `src/store/features.rs`, `src/feature/load.rs`; Modify `src/store/mod.rs` (`SCHEMA_VERSION = 3`, migration, `PlanFilter.standalone`, `SearchResults.features`, `PlanSummary.feature`), `src/store/plans.rs` (store `feature` column, filter), `src/store/search.rs`; Test `tests/store.rs`, `tests/feature_load.rs`.

**Interfaces — Produces:**
```rust
// feature/load.rs
pub struct Feature { meta: FeatureMeta, spec: Spec, plan_id: Option<String>,
                     checklists: Vec<Checklist>, docs: Vec<Doc>, derived: Derived,
                     #[ts(type="string")] dir: PathBuf, has_constitution: bool }
/// Reads spec.md, plan.md (via plan::parse_plan + validate), checklists/*.md, other docs.
pub fn load_feature(tax: &Taxonomy, dir: &Path) -> anyhow::Result<(Feature, Option<Plan>)>;
pub struct FeatureSummary { id, project, feature, title: String, status: FeatureStatus,
                            current: Option<Step>, task_count: u32, done_count: u32,
                            checklist_pending: bool, proposal_pending: bool }
// Store
pub fn upsert_feature(&self, f: &Feature) -> Result<()>;   // replaces FTS rows kind 'feature'/'doc'
pub fn delete_feature_by_dir(&self, dir: &Path) -> Result<Option<String>>;
pub fn get_feature(&self, id: &str) -> Result<Option<Feature>>;
pub fn feature_dir(&self, id: &str) -> Result<Option<PathBuf>>;
pub fn list_features(&self, project: Option<&str>) -> Result<Vec<FeatureSummary>>;
pub fn all_feature_dirs(&self) -> Result<Vec<PathBuf>>;
// PlanFilter { project, tag, standalone: bool }  standalone=true → feature IS NULL
// SearchResults { plans, tasks, topics, features: Vec<FeatureSummary> }
```
`schema_v3.sql` (idempotent like v2): `ALTER TABLE plans ADD COLUMN feature TEXT` guarded by checking `pragma table_info` in Rust before running; `CREATE TABLE IF NOT EXISTS features (id TEXT PRIMARY KEY, project TEXT NOT NULL, dir TEXT NOT NULL UNIQUE, json TEXT NOT NULL)`; `feature_fts_rows(feature_id, fts_rowid)` mirroring `fts_rows`. FTS rows: one `kind='feature'` (title + spec text) and one `kind='doc'` per doc/checklist, `ref` = feature id. Summary counts come from the linked plan's tasks.

- [ ] **Step 1: Failing tests:** `migrates_v2_to_v3` (open a v2 db file created with the old schema strings, reopen → version 3, existing plans intact), `feature_roundtrip` (upsert → get equal; list summary fields; delete_by_dir removes FTS rows), `standalone_filter_hides_feature_plans`, `search_finds_spec_and_doc_text` (accent-insensitive: query `danh gia` finds spec titled `Đánh giá`), `load_feature_fixture` (temp dir with spec + plan + `checklists/security.md` + `docs/notes.md` → counts and `derived.current`).
- [ ] **Step 2:** `cargo test --test store --test feature_load` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit `feat(store): schema v3 with features and feature search`.

### TASK-007: Indexer support for feature folders
- complexity: 4
- model: opus
- effort: medium
- depends_on: [TASK-002, TASK-006]
- status: todo
- tags: [domain/backend]

**Files:** Modify `src/index.rs`, `src/events/mod.rs` (`LiveEvent::FeatureChanged { feature_id: String }`), `src/server/routes.rs::live_type` (`"feature_changed"`); Test `tests/index.rs`.

**Interfaces — Produces:**
- `pub fn index_feature_dir(store: &Store, tax: &Taxonomy, dir: &Path) -> Result<Option<String>>` — `load_feature`, upsert its plan (with `feature` set) and the feature; returns feature id; `None` if `spec.md` missing (then `delete_feature_by_dir`).
- `full_scan`: plans via `classify == Plan`; every feature dir found → `index_feature_dir`; stale features removed like stale plans. `ScanReport` gains `features: usize`.
- Watcher: for a changed path, if `feature_dir_of` is Some → reindex that dir once per debounce batch and emit `FeatureChanged` (and `PlanChanged` when the plan changed); else existing plan handling. Deleting `spec.md` turns the dir's other `.md` back into plans on the next full scan (documented, not live).

- [ ] **Step 1: Failing tests:** `scan_indexes_feature_and_its_plan` (feature + flat plan in same project → 2 plans, 1 feature, plan.feature set), `watch_reindexes_feature_on_checklist_change` (write checklist file, wait for `FeatureChanged` within 3 s, `get_feature` shows the item), `scan_removes_deleted_feature`.
- [ ] **Step 2:** `cargo test --test index` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit `feat(index): index and watch feature folders`.

### TASK-008: Feature operations (shared by MCP and REST)
- complexity: 4
- model: opus
- effort: medium
- depends_on: [TASK-005, TASK-007]
- status: todo
- tags: [domain/backend]

**Files:** Create `src/feature/ops.rs`; Modify `src/mcp.rs` (`known_plan_ids` scans feature dirs too; `create_plan` takes `feature_id`), `src/ops.rs` (export helpers if needed); Test `tests/feature_ops.rs`.

**Interfaces — Produces** (all return `Result<_, OpError>`, take `(store: &Store, tax: &Taxonomy, paths: &Paths, …)`, lock the feature dir across read→write→reindex):
```rust
pub fn safe_feature_dir(store, paths, feature_id: &str) -> Result<PathBuf, OpError>;
pub fn create_feature_op(.., project: &str, title: &str, short_name: Option<&str>,
                         spec_md: &str, requirements_checklist: Option<&str>, today: &str) -> Result<Feature, OpError>;
pub fn update_spec_op(.., feature_id, spec_md: &str) -> Result<Feature, OpError>;
     // keeps track/converge/confirmed_at; status Converged → Active if body changed
pub fn set_track_op(.., feature_id, proposed: Vec<OptStep>, reasons: BTreeMap<String,String>,
                    confirmed: bool, today: &str) -> Result<Feature, OpError>;
     // confirmed=true sets confirmed_at if None; new proposal with confirmed=false keeps confirmed_at
pub fn write_doc_op(.., feature_id, rel_path: &str, md: &str, task_id: Option<&str>,
                    step: Option<Step>) -> Result<Feature, OpError>;
     // allowed: research.md, data-model.md, quickstart.md, analysis.md, contracts/<name>.md, docs/<name>.md
     // (<name> = [a-z0-9][a-z0-9-]*); analysis.md gets tasks_hash of current plan in frontmatter
pub fn write_checklist_op(.., feature_id, domain: &str, md: &str) -> Result<Feature, OpError>;  // append_checklist
pub fn set_checklist_item_op(.., feature_id, domain: &str, chk: &str, checked: bool) -> Result<Feature, OpError>;
pub fn record_converge_op(.., feature_id, gaps: u32, today: &str) -> Result<Feature, OpError>;
     // round = last+1; gaps 0 → status Converged; gaps>0 → Active
pub fn get_constitution_op(paths, project) -> Result<Option<String>, OpError>;
pub fn update_constitution_op(.., project, md) -> Result<(), OpError>;
```
`create_plan` with `feature_id`: writes `<dir>/plan.md` with frontmatter `feature: <dir name>`, sets spec status Draft→Active; error `Invalid("feature already has a plan; use update_plan")` if `plan.md` exists.

- [ ] **Step 1: Failing tests:** `create_feature_numbers_sequentially` (two calls → `001-…`, `002-…`), `update_spec_keeps_track` (Review Focus 2), `set_track_reproposal_keeps_confirmed_at`, `write_doc_rejects_bad_paths` (Review Focus 4: each of `../plan.md`, `/etc/x.md`, `docs/../spec.md`, `docs/a.txt`, `plan.md`, `spec.md` → `OpError::Invalid`), `write_doc_analysis_records_hash`, `checklist_tick_then_append_both_survive` (Review Focus 5), `record_converge_status_transitions`, `create_plan_in_feature_once` and plan id continues the project counter across flat and feature plans.
- [ ] **Step 2:** `cargo test --test feature_ops` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit `feat(feature): write operations under the feature lock`.

### TASK-009: MCP tools for features
- complexity: 3
- model: sonnet
- effort: medium
- depends_on: [TASK-008]
- status: todo
- tags: [domain/ai]

**Files:** Modify `src/mcp.rs` (args structs, `#[tool]` methods, `INSTRUCTIONS`, `CREATE_PLAN_DESC`); Test `tests/mcp.rs`.

**Interfaces — Produces:** tools `create_feature{title, short_name?, spec_markdown, requirements_checklist?, project?}`, `update_spec{feature_id, spec_markdown}`, `set_track{feature_id, proposed: ["clarify"|"checklist"|"analyze"], reasons: {step: text}, confirmed?: bool}`, `get_feature{feature_id}` (read-only), `list_features{project?}` (read-only), `write_doc{feature_id, path, markdown, task_id?, step?}`, `write_checklist{feature_id, domain, markdown}`, `record_converge{feature_id, gaps}`, `get_constitution{project?}`, `update_constitution{project?, markdown}`; `create_plan` gains `feature_id?`. Descriptions state the spec §5 rules each tool enforces (e.g. `write_checklist`: items are "unit tests for requirements writing", generated unchecked). `INSTRUCTIONS` mentions: features for user-visible or multi-step work, plain plans for small work.

- [ ] **Step 1: Failing test** `feature_flow_over_mcp`: initialize → `create_feature` → `set_track(confirmed=true)` → `create_plan{feature_id}` → `write_checklist` → `get_feature` shows `derived.current == "checklist"` or later per state rules, checklist total 1, plan linked; `tools/list` contains all 10 new names.
- [ ] **Step 2:** `cargo test --test mcp feature_flow_over_mcp` → FAIL.
- [ ] **Step 3:** Implement (pattern: `self.blocking(move |ctx| …)`, today from `ctx.today()`).
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5:** Commit `feat(mcp): feature workflow tools`.

### TASK-010: Skills installed by setup
- complexity: 4
- model: opus
- effort: medium
- depends_on: [TASK-009]
- status: todo
- tags: [domain/ai]

**Files:** Modify `assets/skill/SKILL.md.tmpl` (orchestrator); Create `assets/skills/atlas-{constitution,specify,clarify,plan,checklist,tasks,analyze,implement,converge}/SKILL.md`; Modify `src/setup.rs` (install/uninstall all), `build.rs` if assets need rerun-if-changed; Test `tests/setup.rs`, `tests/assets.rs`.

**Interfaces — Produces:** `pub const STEP_SKILLS: &[(&str, &str)]` = (name, `include_str!` content); `install` writes `~/.claude/skills/<name>/SKILL.md` for each; `uninstall` removes each dir; `InstallReport.skill_paths: Vec<PathBuf>` (replaces `skill_path`; update printing).

Content (spec §5, §7; one skill = one step, each with frontmatter `name` + a trigger-rich `description`):
- Orchestrator: when to use features vs plain plans (threshold from §5), the 5-step short path + 3 optional steps with the exact signal table, confirm track before plan, checklist gate before implement, superpowers mapping (brainstorming→specify/clarify, writing-plans→plan/tasks, executing/subagent-driven→implement, verification/code-review→converge) and "store via Plan Atlas, never `docs/superpowers/` or any repo path", tool list, existing taxonomy/complexity sections, **Credits**: spec-kit (github/spec-kit, MIT) and superpowers (obra/superpowers, MIT). Remove the "write it there too" rule.
- Step skills transpose the spec-kit command rules recorded in the spec: clarify ≤ 5 questions one at a time, record `- Q: … → A: …` under `## Clarifications / ### Session YYYY-MM-DD`, apply to the spec via `update_spec`; checklist items `- [ ] CHK### <question> [Dimension, Spec §X]`, no "Verify/Test/Confirm" items, ≥ 80% with a reference, via `write_checklist`; analyze read-only, findings table `ID | Category | Severity | Location(s) | Summary | Recommendation`, ≤ 50 findings, saved with `write_doc(analysis.md)`; tasks fill section 04 with `story`/`covers`, re-check "> 15 tasks" and re-propose analyze; implement checks `gate_open` and asks before proceeding, uses start/complete_task, saves generated notes via `write_doc(docs/…, task_id)`; converge compares code to spec/plan, appends tasks with `converge`/`gap`/`covers` via `update_plan`, then `record_converge(gaps)`, loop until gaps 0.

- [ ] **Step 1: Failing tests:** `install_writes_all_skills` (10 `SKILL.md` exist, each starts with `---\nname: <dir name>`), `uninstall_removes_all_skills`, `orchestrator_has_credits_and_no_repo_copy_rule` (contains `github/spec-kit` and `superpowers`; does not contain `write it there too`).
- [ ] **Step 2:** `cargo test --test setup --test assets` → FAIL.
- [ ] **Step 3:** Write skills and setup changes.
- [ ] **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(setup): install the atlas workflow skills`.

### TASK-011: REST API for features
- complexity: 3
- model: sonnet
- effort: medium
- depends_on: [TASK-008]
- status: todo
- tags: [domain/backend]

**Files:** Modify `src/server/routes.rs`, `web/src/lib/api.ts` (no change unless localized endpoints added); Test `tests/api.rs`.

**Interfaces — Produces:**
- `GET /api/features?project=` → `FeatureSummary[]`; `GET /api/features/{id}` → `{ feature: Feature, plan: Plan | null }`; `GET /api/features/{id}/doc?path=<rel>` → `Doc` (404 if not in `feature.docs`/checklists); `GET /api/projects/{project}/constitution` → `{ markdown: string | null }`.
- `PATCH /api/features/{id}/checklists/{domain}/{chk}` body `{checked: bool}` → `Feature`; `PATCH /api/features/{id}/track` body `{proposed: OptStep[], confirmed: true}` → `Feature` (reasons kept for steps still proposed). Both send `LiveEvent::FeatureChanged`.
- `GET /api/plans` accepts `standalone=1`.

- [ ] **Step 1: Failing tests:** `feature_read_endpoints`, `patch_checklist_updates_file` (file line flips to `[x]`), `patch_track_confirms`, `feature_patch_without_header_forbidden`, `unknown_feature_404`, `doc_path_outside_feature_404`.
- [ ] **Step 2:** `cargo test --test api` → FAIL.
- [ ] **Step 3:** Implement (reuse `blocking`, map `OpError` like `patch_task`).
- [ ] **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(api): feature endpoints`.

### TASK-012: Web — routing, Feature page, Project features block
- complexity: 3
- model: sonnet
- effort: medium
- depends_on: [TASK-011]
- status: todo
- tags: [domain/frontend]

**Files:** Modify `web/src/lib/router.ts` (+test), `web/src/App.svelte`, `web/src/pages/Project.svelte`, `web/src/components/TaskRow.svelte` and `TaskPanel.svelte` (chips `US1`, covers ids, converge round badge), `web/src/components/Search.svelte` (features group), `web/src/lib/refetch.ts` (react to `feature_changed`), `web/src/locales/{en,vi}.json`; Create `web/src/pages/Feature.svelte`, `components/FeatureCard.svelte`, `components/ChecklistView.svelte`, `components/DocTree.svelte`; Tests alongside (`*.test.ts`).

**Interfaces — Produces:**
- `Route` adds `{ page: 'feature'; feature: string; tab: FeatureTab }`, `type FeatureTab = 'flow'|'spec'|'plan'|'checklist'|'docs'`; URL `#/feature/<id>/<tab>`, default tab `flow`.
- Feature page: header (title, `NNN`, status chip, track label), tab bar; Spec tab = DocView of `spec.sections` with FR/SC ids rendered as buttons (emit `highlight(id)` used by TASK-013); Plan tab = embed existing plan document/tasks/flow views for `plan` (refactor `Plan.svelte` body into a component only if needed); Checklist tab = `ChecklistView` with a checkbox per item calling `PATCH …/checklists/{domain}/{chk}`, optimistic with rollback + toast on error; Docs tab = `DocTree` grouped by top folder, click → Drawer with DocView.
- Project page: "Features" grid of `FeatureCard` (title, current step label, done/total, flags) above plans loaded with `standalone=1`.

- [ ] **Step 1: Failing tests:** `router.test.ts` feature routes parse/format round-trip; `ChecklistView.test.ts` (click → PATCH called with `{checked:true}`; failure → checkbox reverts); `FeatureCard.test.ts` (shows "Chờ duyệt checklist"/"Awaiting checklist review" when `checklist_pending`).
- [ ] **Step 2:** `cd web && npm test` → FAIL.
- [ ] **Step 3:** Implement; regenerate TS types with `cargo test` (ts-rs export) before using them.
- [ ] **Step 4:** `npm run check && npm test` → PASS.
- [ ] **Step 5:** Commit `feat(web): feature page, checklist ticking and project features`.

### TASK-013: Web — Flow map and track confirmation
- complexity: 4
- model: opus
- effort: medium
- depends_on: [TASK-012]
- status: todo
- tags: [domain/frontend]

**Files:** Create `web/src/lib/featureFlow.ts` (+`featureFlow.test.ts`), `web/src/components/FeatureFlow.svelte` (+test), `web/src/components/TrackBanner.svelte` (+test); Modify `web/src/pages/Feature.svelte`, locales.

**Interfaces — Produces:**
```ts
export interface FlowColumn { step: Step; view: StepView; artifacts: Artifact[] }
export type Artifact =
  | { kind: 'spec'; stories: string[]; reqs: string[] }
  | { kind: 'doc'; path: string; title: string; task?: string }
  | { kind: 'checklist'; domain: string; checked: number; total: number }
  | { kind: 'tasks'; done: number; total: number; active: string[] }
  | { kind: 'rounds'; rounds: ConvergeRound[] };
export function buildFlow(feature: Feature, plan: Plan | null): FlowColumn[];   // 8 columns, Step order
export function relatedTo(id: string, feature: Feature, plan: Plan | null): { tasks: string[]; docs: string[] };
```
Artifact placement: spec.md → specify; `## Clarifications` → clarify; plan.md, research, data-model, quickstart, contracts/* → plan; domain checklists → checklist; tasks summary → tasks; analysis.md → analyze; docs with `task` → implement (listed under their task); rounds → converge. `relatedTo('FR-003')` = tasks whose `covers` contains it + docs whose task is one of them.
Rendering (spec §8 sketch): one box per step with ✓/●/○/◌ states (Skipped dimmed, reason in `title`), current step marked "Đang ở"/"Current", flags as small warning badges, artifacts listed under each box, click artifact → Drawer; requirement chip click → highlight (dim everything not in `relatedTo`), requirements with no task marked "chưa có task"/"no task yet". Horizontal scroll on narrow screens; keyboard focusable boxes.
TrackBanner: shown when `!track.confirmed`; toggles for clarify/checklist/analyze pre-set from `proposed` with reasons; "Xác nhận"/"Confirm" → `PATCH /api/features/{id}/track`.

- [ ] **Step 1: Failing tests:** `buildFlow` places each artifact kind in the right column and keeps 8 columns with Skipped states; `relatedTo` for FR-003; `FeatureFlow.test.ts` renders current marker and dims on highlight; `TrackBanner.test.ts` confirm sends `{proposed:['checklist'], confirmed:true}` after unticking clarify.
- [ ] **Step 2:** `npm test` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `npm run check && npm test && npm run build && npm run size` → PASS, size ≤ 200 KB gzip.
- [ ] **Step 5:** Commit `feat(web): feature flow map and track confirmation`.

### TASK-014: README (en/vi) and GitHub Pages site
- complexity: 3
- model: sonnet
- effort: medium
- depends_on: [TASK-010, TASK-013]
- status: todo
- tags: [type/docs]

**Files:** Modify `README.md`, `README.vi.md`, `site/index.html`, `site/main.js` (i18n strings en/vi), `site/styles.css` if needed; Create screenshots `site/assets/shots/feature-flow-{light,dark,vi}.webp`, `docs/images/feature-flow.png`; Modify `CHANGELOG.md` (Unreleased).

Content (spec §9): new section "What Plan Atlas sets up when you install it" / "Cài Plan Atlas thì nó làm gì": the workflow diagram (short path + optional steps with the signal table), when plain plans are used, store layout tree, the 10 skills and the MCP tools installed, web Flow/Checklist actions, store-only note (no repo copies; back up `~/.plan-atlas` yourself), **Credits** to github/spec-kit and obra/superpowers. Update Features, Plan format (task fields `story`/`covers`/`converge`/`gap`), Architecture. Site: a new section after "Five ways to read a plan" presenting spec → plan → tasks → implement → converge with the Flow screenshot, plus FAQ entry "Do I have to run all 9 steps?".

- [ ] **Step 1:** Seed a demo feature with `PLAN_ATLAS_HOME=$(mktemp -d)` via the MCP flow test fixture or a script in the scratchpad; run the app and capture screenshots with the `agent-browser` skill (light, dark, vi).
- [ ] **Step 2:** Write README/README.vi/site/CHANGELOG changes.
- [ ] **Step 3:** Verify: `cargo test --test assets` still passes; open `site/index.html` in agent-browser, check both languages render the new section and no console errors.
- [ ] **Step 4:** Commit `docs: describe the spec-driven workflow in README and site`.

## 05. Risks & Rollback

- **Misclassifying existing files as non-plans** → data looks lost. Mitigation: TASK-002 regression tests; classification only changes inside dirs that match the name regex *and* contain `spec.md`. Rollback: revert TASK-002; index rebuilds from files.
- **Schema v3 migration** on users' databases. Mitigation: idempotent migration, test from a real v2 file. Rollback: SQLite is disposable — delete `atlas.db` and rescan.
- **Concurrent writers** (web, several `plan-atlas mcp` processes). Mitigation: every op holds `lock_dir(feature dir)` across read→write→reindex; numbering holds the project dir lock.
- **Skill conflicts with superpowers** writing to `docs/superpowers/`. Mitigation: orchestrator skill states storage rule explicitly; user CLAUDE.md still wins.
- **JS budget** with new page and map. Mitigation: no new deps, `npm run size` in TASK-013.
- Each task is a separate commit on `main`; any task can be reverted independently in reverse order.
