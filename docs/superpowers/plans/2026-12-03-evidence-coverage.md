---
title: Evidence and requirement coverage
tags: [type/feature, domain/backend, domain/frontend, type/docs]
related:
  - { to: PLAN-plan-atlas-001, type: extends }
---

# Evidence & Coverage Implementation Plan

## 01. Overview

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every requirement of a feature gets a state derived from evidence (commits the binary found, checks the hook saw pass, human confirmation) instead of from the agent's word, and a feature only becomes `converged` when every requirement is `verified`.

**Architecture:** A new `src/evidence/` module owns append-only JSONL files next to each plan (`evidence/<plan_id>.jsonl`) and per feature (`evidence/confirmations.jsonl`); no MCP tool accepts their content. `complete_task` (MCP and CLI) takes optional commits and check commands, verifies commits with `git` and matches checks against `post_tool` hook events by a blake3 hash of the command. A pure function derives each requirement's state from spec + plan + evidence; it feeds `Derived.coverage`, the converge gate and a new Coverage tab.

**Tech Stack:** Rust (axum, rusqlite, rmcp, serde, ts-rs, blake3, clap), Svelte 5 + Vite + TypeScript, vitest. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-03-evidence-coverage-design.md` (Vietnamese). Section numbers below (§N) refer to it.

### Source of truth

**The spec is the source of truth. This plan is only a route through it.**

- Read the whole spec before TASK-001, and re-read the sections a task cites before starting that task.
- Where this plan and the spec disagree, the spec wins. Follow the spec and record the difference in the PR description under "Plan deviations".
- Where this plan is silent, the spec decides. Where both are silent, follow the existing code's conventions and note the choice.
- Names of types, functions and modules in this plan are choices the spec leaves to the builder (§12). Keep them as written so tasks fit together; behavior, record formats, state tables and limits come from the spec and may not be changed.
- If the spec turns out to be wrong or impossible against the real code or the real hook payloads, stop that task and ask the user. Do not silently pick a different behavior. Never edit the spec to match the code.
- A task is done only when its tests pass **and** its behavior matches the cited spec sections.

### Global Constraints

- RAM idle ≤ 40 MB with 1,000 plans (`scripts/bench-memory.sh`); JS gzip ≤ 200 KB (`npm run size`); binary ≤ 20 MB (§2).
- No new cargo or npm dependencies. The web app uses `npm` (the repo has `package-lock.json` and CI runs `npm ci`); do not switch package manager.
- Still 18 MCP tools and 10 skills: no new tool, no new skill (§2).
- Hook: always exit 0, print nothing, return within 200 ms, swallow every error (§8).
- Evidence files are the source of truth; deleting the SQLite database must lose no evidence (§2, §4).
- No MCP tool, `update_plan` or `write_doc` may write into `evidence/` (§2, §4.1).
- The hook stores no raw command text and no command output, only `cmd_hash` and `ok` (§7.2).
- Closing a task is never refused for missing evidence; it is refused only when the latest observed run of a declared check failed (§7.3).
- Limits (§4.2): command ≤ 500 chars, note ≤ 500 chars, ≤ 10 checks and ≤ 20 commits per completion, ≤ 200 files per commit. Over a count or length limit → `OpError::Invalid`, nothing written; files are truncated to 200.
- Server security unchanged: 127.0.0.1 only, Host check, writes need `X-Plan-Atlas: 1`.
- Every new UI string exists in `web/src/locales/en.json` and `vi.json`. Evidence labels `observed` / `declared` are text, never color alone (§9.1).
- Rust types shown on the web: `#[ts(export, export_to = "../web/src/lib/generated/")]`. New fields on existing serialized types carry `#[serde(default)]` so data cached by 0.3.x still loads.
- All writes under `lock_dir(<plan's directory>)`; evidence appended before the plan's status line changes.
- CI gates: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cd web && npm run check && npm test && npm run build && npm run size`.
- Commit messages follow the repo's style (`feat(scope): …`, `fix(scope): …`, `docs: …`, `test(scope): …`).
- Test names and their asserted values in this plan are binding; the harness around them (sync or async, helper structs, fixtures) follows the style already used in each test file.

### Review Focus

1. A declared commit that is not a hex string (`--output=/tmp/x`, `HEAD; rm -rf .`, empty) → never passed to `git`; stored with `verified: false` (pinned in TASK-002).
2. An evidence file whose last line was cut off mid-write, or holds an unknown `type` → the other records still load and the plan gets one warning (pinned in TASK-001).
3. A task that was `verified`, then reopened and closed again from the web or through `update_plan` → it is `claimed`, the old evidence does not carry over (pinned in TASK-004, TASK-005).
4. A hook payload with no `tool_input.command`, a 1 MB command, or an unknown `tool_response` shape → ignored or hashed without error, exit 0 within 200 ms (pinned in TASK-006).
5. `covers` naming a requirement the spec does not have (`FR-999`), a feature with no `plan.md`, or a task whose `covers` grew after completion → no panic; unknown ids are ignored, every requirement is `uncovered`, the added requirement is `claimed` (pinned in TASK-008).

## 02. Requirements & Scope

In scope: everything under "Mục tiêu" in spec §2, in the order fixed by §3: evidence model and store, `complete_task` with commit verification, post-command hook, then requirement states, the converge gate and the Coverage tab; plus skills and docs (§10).

Out of scope (spec §2 "Không làm" and §13): comments or review on specs and plans, static export, cost/tokens, hooks for other agents, running tests on the agent's behalf, an LLM judge, per-subagent session links, a "confirm all" button, a "lite" install.

## 03. Technical Analysis

### Current Architecture

- `src/ops.rs::set_task_status_op` rewrites one status line under the plan directory's lock and reindexes. MCP `start_task` / `complete_task`, REST `PATCH /api/plans/{id}/tasks/{task}` and the `task` CLI all call it.
- `src/events/hook.rs` handles `PreToolUse`, `SubagentStart`, `SubagentStop`, `SessionEnd`. On the PreToolUse of `start_task` it links the session to a task (`Store::set_session_task`); on the PreToolUse of `complete_task` or `plan-atlas task done` it **clears** the link, before the tool runs.
- `src/store/events.rs`: table `events(at, session_id, agent_id, role, kind, tool, step_json, plan_id, task_id)`; `insert_event` copies the session's link into the row. `sessions` holds one task per session. Events are pruned after `EVENT_RETENTION_DAYS`. Schema version 4 (`src/store/mod.rs`).
- `src/feature/load.rs::load_feature` reads a feature folder and calls `feature::state::derive`; the resulting `Feature` (with `Derived`) is cached as JSON in SQLite by `index_feature`. `index_file` on any file of a feature folder reindexes the whole folder.
- `src/feature/ops.rs::record_converge_op` appends `{round, gaps, at}` to the spec frontmatter and sets `converged` when `gaps == 0`.
- `src/mcp.rs::update_plan` overwrites the whole plan Markdown.
- `src/setup.rs::HOOK_EVENTS` is `[(&str, bool); 4]`; `merge_hooks` uses matcher `*`. `src/launch.rs::refresh_installed_skills` updates skills at launch.
- Web: `web/src/pages/Feature.svelte` has tabs `flow | spec | plan | checklist | docs`; `FeatureFlow.svelte` computes uncovered requirements on the client.

### Existing Problems

Stated in spec §1: task completion, converge and "done" are all self-reported; the hook cannot tell a passing command from a failing one.

### Proposed Architecture

```
src/evidence/
  mod.rs      re-exports
  model.rs    Completion, CommitEvidence, CheckEvidence, CheckResult, Via,
              Confirmation, TaskLevel, TaskEvidence
  store.rs    JSONL paths, append, read, "latest wins"
  verify.rs   cmd_hash, verify_commit
  ops.rs      complete_task_op, note_status_changes
src/feature/coverage.rs   ReqState, ReqCoverage, CoverageCounts, Coverage, derive_coverage
```

Data flow for one completion: `complete_task_op` → (verify commits, match checks in `events`) → refuse, or append a `completion` line → set status `done` → `index_file` (reindexes the feature, so `Derived.coverage` is fresh) → remove the task's session links.

## 04. Task Breakdown

### TASK-001: Evidence model and JSONL store
- complexity: 3
- depends_on: []
- status: todo

Spec: §4.1, §4.2.

**Files:**
- Create: `src/evidence/mod.rs`, `src/evidence/model.rs`, `src/evidence/store.rs`
- Modify: `src/lib.rs` (add `pub mod evidence;`)
- Test: `tests/evidence_store.rs`

**Interfaces — Produces:**

```rust
// model.rs — all derive Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS (exported)
#[serde(rename_all = "snake_case")] pub enum CheckResult { Pass, Unobserved }
#[serde(rename_all = "snake_case")] pub enum Via { Mcp, Cli, Web, Plan }
#[serde(rename_all = "snake_case")] pub enum TaskLevel { Claimed, Implemented, Verified } // Ord, in this order
pub struct CommitEvidence { pub sha: String, pub verified: bool,
    #[serde(default)] pub repo: Option<String>, #[serde(default)] pub files: Vec<String> }
pub struct CheckEvidence { pub command: String, pub result: CheckResult,
    #[serde(default)] pub observed_at: Option<String> }
pub struct Completion { pub task: String, pub at: String, pub via: Via,
    #[serde(default)] pub covers: Vec<String>, #[serde(default)] pub commits: Vec<CommitEvidence>,
    #[serde(default)] pub checks: Vec<CheckEvidence>, #[serde(default)] pub edits_observed: u32,
    #[serde(default)] pub note: Option<String> }
pub struct Confirmation { pub requirement: String, pub confirmed: bool, pub at: String }
pub struct TaskEvidence { pub task: String, pub level: TaskLevel, pub completion: Completion }
pub fn task_level(c: Option<&Completion>) -> TaskLevel;          // spec §5.1 table

// store.rs
pub const EVIDENCE_DIR: &str = "evidence";
pub fn completions_path(plan_path: &Path, plan_id: &str) -> PathBuf; // <plan dir>/evidence/<plan_id>.jsonl
pub fn confirmations_path(feature_dir: &Path) -> PathBuf;            // <dir>/evidence/confirmations.jsonl
pub fn append_completion(path: &Path, c: &Completion) -> io::Result<()>;
pub fn append_confirmation(path: &Path, c: &Confirmation) -> io::Result<()>;
/// Latest completion per task id. Missing file = empty, no warning.
pub fn read_completions(path: &Path) -> (BTreeMap<String, Completion>, Vec<Warning>);
/// Requirement ids whose latest confirmation has `confirmed: true`.
pub fn read_confirmed(path: &Path) -> (BTreeSet<String>, Vec<Warning>);
```

On disk each line is one JSON object with `"type":"completion"` or `"type":"confirmation"` plus the fields above (use an internally tagged enum for (de)serialization). Appends create `evidence/` if missing, open with append, write one line ending in `\n`.

- [ ] **Step 1: Write the failing tests** in `tests/evidence_store.rs`:

```rust
#[test] fn completion_round_trips_as_one_json_line()      // file has exactly 1 line, starts with {"type":"completion"
#[test] fn latest_completion_per_task_wins()              // append TASK-001 twice, map["TASK-001"].at == second
#[test] fn missing_file_is_empty_without_warning()
#[test] fn bad_lines_are_skipped_with_one_warning()       // lines: valid, `{"type":"completion","task":"TA` (cut), `{"type":"weird"}`, valid
                                                          // → 2 completions, warnings.len() == 1, code "invalid_evidence"
#[test] fn latest_confirmation_wins()                     // confirm SC-001, revoke SC-001, confirm FR-002 → set == {FR-002}
#[test] fn paths_follow_spec()                            // completions_path("/k/shop/003-x/plan.md","PLAN-shop-012")
                                                          //   == "/k/shop/003-x/evidence/PLAN-shop-012.jsonl"
#[test] fn task_level_table()                             // None → Claimed; empty completion → Claimed;
                                                          // only unverified commit + unobserved check → Claimed;
                                                          // verified commit → Implemented; edits_observed 3 → Implemented;
                                                          // one Pass check → Verified
```

- [ ] **Step 2:** Run `cargo test --test evidence_store`. Expected: compile error (module missing).
- [ ] **Step 3:** Implement the module as specified in Interfaces.
- [ ] **Step 4:** Run `cargo test --test evidence_store`. Expected: PASS. Run `cargo clippy --all-targets -- -D warnings`.
- [ ] **Step 5:** Commit: `feat(evidence): model and append-only JSONL store`.

### TASK-002: Commit verification and command hashing
- complexity: 3
- depends_on: [TASK-001]
- status: todo

Spec: §7.1, §7.2 (`cmd_hash`).

**Files:**
- Create: `src/evidence/verify.rs`
- Test: `tests/evidence_verify.rs`

**Interfaces — Produces:**

```rust
/// blake3 hex of the command with outer whitespace trimmed and every
/// whitespace run collapsed to one space.
pub fn cmd_hash(command: &str) -> String;
/// Never fails. `sha` must match ^[0-9a-fA-F]{4,40}$ or git is not run.
pub fn verify_commit(cwd: &Path, sha: &str) -> CommitEvidence;
```

`verify_commit` runs the `git` binary (as `src/import.rs` / `src/project.rs` already detect repositories; reuse their helper if one exists): resolve `<sha>^{commit}` to the full sha, read the repo root, list the commit's changed files (first 200). Every `git` call is bounded by a 2 second timeout (kill the child on timeout). Any failure → `CommitEvidence { sha: <as declared>, verified: false, repo: None, files: [] }`.

- [ ] **Step 1: Write the failing tests** (create a temp repo with `git init`, set `user.name`/`user.email` locally, commit two files):

```rust
#[test] fn cmd_hash_ignores_spacing()        // cmd_hash("  cargo   test\treview ") == cmd_hash("cargo test review")
#[test] fn cmd_hash_differs_on_content()     // "cargo test" != "cargo test --lib"
#[test] fn real_commit_is_verified()         // short sha in → verified, sha.len()==40, repo == canonical temp dir, files == ["a.rs","b.rs"]
#[test] fn unknown_sha_is_declared_only()    // "deadbeef" → verified false, sha == "deadbeef", files empty
#[test] fn not_a_repo_is_declared_only()     // cwd = empty temp dir
#[test] fn hostile_sha_never_reaches_git()   // "--output=/tmp/x", "HEAD; rm -rf .", "", "zzzz" → verified false, sha kept as given
```

- [ ] **Step 2:** Run `cargo test --test evidence_verify`. Expected: FAIL to compile.
- [ ] **Step 3:** Implement `verify.rs`.
- [ ] **Step 4:** Run the test. Expected: PASS.
- [ ] **Step 5:** Commit: `feat(evidence): verify declared commits and hash commands`.

### TASK-003: Events schema v5 and evidence queries
- complexity: 3
- depends_on: []
- status: todo

Spec: §7.2 (hook storage, start mark, session link), §7.3 step 5.

**Files:**
- Modify: `src/store/mod.rs` (schema v5), `src/store/events.rs`
- Test: `tests/store.rs`

**Interfaces — Produces:**

```rust
// EventKind gains: PostTool => "post_tool", TaskStart => "task_start"
// HookEvent gains: pub ok: Option<bool>, pub cmd_hash: Option<String>   (existing constructors pass None)
impl Store {
    /// Marker row: kind task_start, session_id "", agent_id "main", role "main", plan/task set explicitly.
    pub fn insert_task_start(&self, plan_id: &str, task_id: &str, at: i64) -> Result<()>;
    /// Insert a post_tool row only if the session is linked to a task; returns whether it was stored.
    pub fn insert_post_tool(&self, ev: &HookEvent) -> Result<bool>;
    pub fn clear_task_sessions(&self, plan_id: &str, task_id: &str) -> Result<()>;
    /// Latest post_tool row with this hash for the task, after its latest task_start
    /// marker (all retained rows when no marker). Returns (ok, at_ms).
    pub fn latest_check(&self, plan_id: &str, task_id: &str, cmd_hash: &str) -> Result<Option<(bool, i64)>>;
    /// pre_tool rows with tool in (Edit, Write, NotebookEdit) for the task after its latest marker.
    pub fn edits_observed(&self, plan_id: &str, task_id: &str) -> Result<u32>;
    pub fn has_post_tool_events(&self) -> Result<bool>;
}
```

Migration: `SCHEMA_VERSION = 5`; add columns `ok INTEGER` and `cmd_hash TEXT` to `events` with the check-then-`ALTER TABLE` pattern of `add_feature_column`. Existing queries (`live_agents`, `task_log`, `steps_after`) must keep ignoring the two new kinds.

- [ ] **Step 1: Write the failing tests** in `tests/store.rs`:

```rust
#[test] fn v4_database_migrates_to_v5()               // open a v4 db fixture (or downgrade user_version + drop columns), reopen, columns exist
#[test] fn post_tool_is_stored_only_when_linked()     // unlinked → false, 0 rows; after set_session_task → true
#[test] fn latest_check_takes_newest_after_marker()   // marker@10, fail@20, pass@30 → Some((true,30));
                                                      // then marker@40 → None; fail@50 → Some((false,50))
#[test] fn latest_check_without_marker_uses_all_rows()
#[test] fn edits_observed_counts_edit_tools_after_marker() // Edit, Write, Bash, NotebookEdit after marker → 3
#[test] fn clear_task_sessions_removes_only_that_task()
#[test] fn new_kinds_do_not_appear_in_live_or_log()   // live_agents() and task_log() unchanged by post_tool / task_start rows
```

- [ ] **Step 2:** Run `cargo test --test store`. Expected: FAIL to compile.
- [ ] **Step 3:** Implement the migration and methods.
- [ ] **Step 4:** Run `cargo test --test store --test hook`. Expected: PASS.
- [ ] **Step 5:** Commit: `feat(store): schema v5 with post-tool events and task start marks`.

### TASK-004: Completing a task with evidence
- complexity: 5
- depends_on: [TASK-001, TASK-002, TASK-003]
- status: todo

Spec: §7.3, §7.2 (matching, start mark, link removal), §4.1 (write guard), §4.2 (reading rules).

**Files:**
- Create: `src/evidence/ops.rs`
- Modify: `src/ops.rs` (`set_task_status_op`), `src/feature/ops.rs` (`check_doc_path`), callers in `src/mcp.rs`, `src/server/routes.rs`, `src/main.rs` (pass the new argument only; their features come in TASK-005 and TASK-010)
- Test: `tests/evidence_ops.rs`, `tests/ops.rs`, `tests/feature_ops.rs`

**Interfaces — Produces:**

```rust
// evidence/ops.rs
#[derive(Debug, Default, Clone)]
pub struct EvidenceInput { pub commits: Vec<String>, pub checks: Vec<String>, pub note: Option<String> }
pub struct CompleteOutcome { pub plan: Plan, pub level: TaskLevel, pub hints: Vec<String> }
/// `cwd`: where to look for the git repository (None = commits stay unverified).
pub fn complete_task_op(store: &Store, tax: &Taxonomy, paths: &Paths, plan_id: &str, task_id: &str,
    evidence: Option<EvidenceInput>, via: Via, cwd: Option<&Path>) -> Result<CompleteOutcome, OpError>;

// ops.rs — signature gains `via`
pub fn set_task_status_op(store: &Store, tax: &Taxonomy, paths: &Paths, plan_id: &str, task_id: &str,
    status: TaskStatus, via: Via) -> Result<Plan, OpError>;
```

Behavior of `complete_task_op`, all inside one `lock_dir(<plan dir>)`:

1. Validate ids and limits (Global Constraints). Violations → `OpError::Invalid`, nothing written.
2. For each declared check: `store.latest_check(plan, task, &cmd_hash(cmd))`. `Some((false, at))` → return `OpError::Invalid("check failed: `<cmd>` last ran unsuccessfully at <RFC 3339 time>; fix it and run it again, or leave it out")`. No file changes, session links untouched.
3. Build the `Completion`: `covers` = the task's current `covers`; commits via `verify_commit` when `cwd` is given; checks `Pass` (with `observed_at`) or `Unobserved`; `edits_observed` from the store; `at` = now in RFC 3339 with the local offset (reuse the local-offset helper `src/feature` already has).
4. `append_completion`, then write the status line, then `index_file`, then `store.clear_task_sessions`.
5. `hints`: when the plan belongs to a feature and the level is `Claimed`, one line saying so; when a check is `Unobserved` and `!store.has_post_tool_events()`, one line suggesting `plan-atlas setup` (§7.3 step 5).

`set_task_status_op`: `Done` → `complete_task_op(.., None, via, None)` and return its plan (so every path into `done` writes a completion); `InProgress` → write status then `store.insert_task_start`; other statuses unchanged.

`check_doc_path` rejects any relative path whose first component is `evidence` (so `write_doc` cannot touch it).

- [ ] **Step 1: Write the failing tests** in `tests/evidence_ops.rs` (copy the `Env` helper pattern from `tests/feature_ops.rs`; a feature `001-product-reviews` with `TASK-001` covering `FR-001`):

```rust
#[test] fn completing_without_evidence_writes_empty_completion() // status done, level Claimed, file has 1 line, via Mcp, covers ["FR-001"]
#[test] fn verified_commit_makes_task_implemented()              // cwd = temp git repo
#[test] fn observed_passing_check_makes_task_verified()          // start (marker), link session, insert_post_tool ok → Verified, observed_at set
#[test] fn unobserved_check_stays_claimed_and_hints_setup()      // no post_tool rows at all → hints contains "plan-atlas setup"
#[test] fn failed_check_refuses_and_changes_nothing()            // Err(Invalid), status still in_progress, no evidence file, sessions row still there
#[test] fn rerun_after_refusal_is_accepted()                     // insert a later ok row for the same hash → Ok, Verified
#[test] fn pass_before_reopen_does_not_count()                   // pass, complete, set InProgress (new marker), complete with same check → Unobserved
#[test] fn reopen_then_close_from_web_drops_old_evidence()       // Verified, set Todo, set_task_status_op(Done, Via::Web) → Claimed
#[test] fn success_removes_the_tasks_session_links()
#[test] fn over_limit_input_is_invalid()                         // 11 checks; a 501-char command; 21 commits; 501-char note
#[test] fn plain_plan_evidence_lands_next_to_the_plan()          // <project>/evidence/<plan_id>.jsonl
```

and in `tests/feature_ops.rs`: `write_doc_rejects_evidence_paths` (`evidence/x.md`, `evidence/PLAN-shop-001.jsonl` → `Invalid`); in `tests/ops.rs`: `in_progress_writes_a_start_marker`.

- [ ] **Step 2:** Run `cargo test --test evidence_ops`. Expected: FAIL to compile.
- [ ] **Step 3:** Implement `evidence/ops.rs`, change `set_task_status_op` and `check_doc_path`, update the three callers to pass `Via::Mcp` / `Via::Web` / `Via::Cli`.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS (existing tests updated only for the new argument).
- [ ] **Step 5:** Commit: `feat(evidence): complete tasks with verified evidence`.

### TASK-005: MCP `complete_task` evidence, `update_plan` status diff, CLI flags
- complexity: 3
- depends_on: [TASK-004]
- status: todo

Spec: §7.3 (MCP, CLI), §4.2 (`via: "plan"`), §7.2 (marker on every path), §10 (tool descriptions).

**Files:**
- Modify: `src/mcp.rs`, `src/main.rs`, `src/evidence/ops.rs`
- Test: `tests/mcp.rs`, `tests/cli.rs`

**Interfaces — Produces:**

```rust
// mcp.rs
pub struct EvidenceArgs { #[serde(default)] pub commits: Vec<String>, #[serde(default)] pub checks: Vec<String>, pub note: Option<String> }
pub struct CompleteTaskArgs { pub plan_id: String, pub task_id: String, pub evidence: Option<EvidenceArgs> }
// Ctx gains `cwd: PathBuf`. complete_task returns { plan, level, hints }.

// evidence/ops.rs — called by update_plan after write_and_index, under the same lock
/// Tasks that became `done` get an empty completion (via Plan); tasks that became
/// `in_progress` get a start marker. Tasks absent from `old` count as not done.
pub fn note_status_changes(store: &Store, plan_path: &Path, old: &Plan, new: &Plan) -> Result<(), OpError>;

// main.rs
// TaskAction::Done { plan_id, task_id, #[arg(long = "commit")] commits: Vec<String>,
//                    #[arg(long = "check")] checks: Vec<String>, #[arg(long)] note: Option<String> }
```

CLI `task done` calls `complete_task_op` with `Via::Cli`, `cwd = current_dir`, evidence `None` when no flag was given; it prints `TASK-004 → done (<level>)` and each hint on stderr; a refusal exits non-zero with the message.

Tool descriptions: `complete_task` explains the optional `evidence` object, that checks must be the exact command as run and not piped, and that a failing check refuses the call; keep the tool count at 18.

- [ ] **Step 1: Write the failing tests:**

```rust
// tests/mcp.rs
#[tokio::test] async fn complete_task_accepts_evidence_and_reports_level()
#[tokio::test] async fn complete_task_without_evidence_still_works()      // old call shape, result has level "claimed"
#[tokio::test] async fn complete_task_refusal_is_a_tool_error()           // is_error, text contains the command
#[tokio::test] async fn update_plan_marking_done_writes_plan_completion() // TASK-001 todo→done in markdown → via "plan", empty commits/checks
#[tokio::test] async fn update_plan_cannot_carry_old_evidence_over()      // verified → update_plan sets todo → update_plan sets done → claimed
#[tokio::test] async fn tool_list_still_has_18_tools()
// tests/cli.rs
#[test] fn task_done_accepts_commit_check_and_note_flags()
#[test] fn task_done_exits_nonzero_when_refused()
```

- [ ] **Step 2:** Run `cargo test --test mcp --test cli`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS.
- [ ] **Step 5:** Commit: `feat(mcp): evidence on complete_task and the task CLI`.

### TASK-006: Hook records command outcomes
- complexity: 4
- depends_on: [TASK-003]
- status: todo

Spec: §7.2 (hook table, link change), §8 (hook guarantees).

**Files:**
- Modify: `src/events/hook.rs`
- Test: `tests/hook.rs`

**First, check the real payloads (§7.2 asks for this).** In a scratch project, register a throwaway command hook for `PostToolUse` and `PostToolUseFailure` (matcher `Bash`) that appends stdin to a file, run `true` and `false` through Claude Code's Bash tool, and read the file. Record in the PR description which event each produced and the shape of `tool_response` / `error`. If you cannot run this (hooks cannot be loaded in your session), say so in the PR description and implement the defensive rule below unchanged.

**Outcome rule** (covers both possibilities):

| Event | Condition | Stored |
|---|---|---|
| `PostToolUseFailure` | `is_interrupt == true` | nothing |
| `PostToolUseFailure` | otherwise | `ok = false` |
| `PostToolUse` | `tool_response` is a JSON string (error text) | `ok = false` |
| `PostToolUse` | `tool_response.interrupted == true` | nothing |
| `PostToolUse` | otherwise | `ok = true` |

Only `tool_name == "Bash"` with a string `tool_input.command` is stored, through `Store::insert_post_tool` (which drops it when the session has no task link). `cmd_hash` uses `evidence::verify::cmd_hash`. `tool` and `step` stay `None` for these rows.

**Link change:** the hook no longer clears the session link on `complete_task` or `plan-atlas task done`; remove `Link::Done` and its branches. `SessionEnd` still clears. (The op clears the link after a successful completion, TASK-004.)

- [ ] **Step 1: Write the failing tests** in `tests/hook.rs` (use the file's existing way of feeding a JSON payload to `run_hook`):

```rust
#[test] fn post_tool_use_on_linked_session_stores_ok_and_hash()   // latest_check(plan, task, cmd_hash("cargo test")) == Some((true, _))
#[test] fn post_tool_use_failure_stores_not_ok()
#[test] fn interrupted_failure_is_ignored()
#[test] fn string_tool_response_counts_as_failure()
#[test] fn post_tool_use_without_link_stores_nothing()
#[test] fn non_bash_post_tool_use_is_ignored()                    // tool_name "Write"
#[test] fn raw_command_text_is_not_in_the_database()              // SELECT over events: no column contains "s3cr3t-token"
#[test] fn odd_payloads_never_fail()                              // no tool_input; command is a number; 1 MB command → returns, nothing panics
#[test] fn complete_task_pre_tool_keeps_the_session_link()        // previously cleared
#[test] fn session_end_still_clears_the_link()
#[test] fn hook_returns_within_deadline_for_post_events()         // same timing assertion the file already uses
```

- [ ] **Step 2:** Run `cargo test --test hook`. Expected: FAIL.
- [ ] **Step 3:** Implement. Update the existing test that expected the link to be cleared on completion.
- [ ] **Step 4:** Run `cargo test --test hook`. Expected: PASS.
- [ ] **Step 5:** Commit: `feat(hook): record whether Bash commands succeeded`.

### TASK-007: Install and upgrade the two new hook events
- complexity: 3
- depends_on: [TASK-006]
- status: todo

Spec: §8.

**Files:**
- Modify: `src/setup.rs`, `src/launch.rs`
- Test: `tests/setup.rs`, `tests/launch.rs`

**Interfaces — Produces:**

```rust
// setup.rs
const HOOK_EVENTS: [(&str, Option<&str>); 6] = [
    ("PreToolUse", Some("*")), ("SubagentStart", None), ("SubagentStop", None), ("SessionEnd", None),
    ("PostToolUse", Some("Bash")), ("PostToolUseFailure", Some("Bash")),
];
/// After an upgrade: only when settings.json already holds one of our handlers,
/// add the events that are missing (timestamped backup first, as `install` does).
/// Returns whether the file was rewritten. Never installs hooks from nothing.
pub fn refresh_hooks(claude_home: &Path, bin: &Path) -> Result<bool>;
```

`launch.rs` calls `refresh_hooks` next to `refresh_installed_skills` (serve only; `mcp` and `hook` never edit `settings.json`). The setup summary text (the line listing the hook events) names all six. `remove_hooks` already walks every event; confirm it removes the two new ones.

- [ ] **Step 1: Write the failing tests:**

```rust
// tests/setup.rs
#[test] fn merge_adds_six_events_with_bash_matcher_on_post_events()
#[test] fn merge_is_idempotent_with_six_events()
#[test] fn refresh_hooks_adds_missing_events_to_a_0_3_install()   // settings with our 4 old events → true, 6 events, backup file exists
#[test] fn refresh_hooks_keeps_other_peoples_hooks()              // a foreign PostToolUse group survives, in place
#[test] fn refresh_hooks_does_nothing_when_we_are_not_installed() // no handler of ours → false, file bytes unchanged, no backup
#[test] fn refresh_hooks_does_nothing_when_up_to_date()           // false, no backup
#[test] fn uninstall_removes_all_six_events()
```

- [ ] **Step 2:** Run `cargo test --test setup`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test --test setup --test launch`. Expected: PASS.
- [ ] **Step 5:** Commit: `feat(setup): install and upgrade post-command hooks`.

### TASK-008: Requirement coverage derivation
- complexity: 4
- depends_on: [TASK-001]
- status: todo

Spec: §5.1, §5.2, §5.3, §4.2 (covers snapshot).

**Files:**
- Create: `src/feature/coverage.rs`
- Modify: `src/feature/mod.rs`, `src/feature/state.rs` (`Derived`), `src/feature/load.rs` (`load_feature`, `Feature`, `FeatureSummary`), `src/store/features.rs` (summary), `src/plan/model.rs` only if warnings need a home
- Test: `tests/coverage.rs`, `tests/feature_load.rs`

**Interfaces — Produces:**

```rust
// coverage.rs — exported to TS
#[serde(rename_all = "snake_case")]
pub enum ReqState { Uncovered, Planned, Claimed, Implemented, Verified }
pub struct ReqCoverage { pub id: String, pub state: ReqState, pub tasks: Vec<String>, pub confirmed: bool }
#[derive(Default)] pub struct CoverageCounts { pub uncovered: u32, pub planned: u32, pub claimed: u32, pub implemented: u32, pub verified: u32 }
#[derive(Default)] pub struct Coverage { pub requirements: Vec<ReqCoverage>, pub counts: CoverageCounts }
impl Coverage { pub fn unverified(&self) -> u32; }   // requirements not in state Verified
pub fn derive_coverage(spec: &Spec, plan: Option<&Plan>,
    completions: &BTreeMap<String, Completion>, confirmed: &BTreeSet<String>) -> Coverage;

// state.rs
pub struct Derived { /* existing */ #[serde(default)] pub coverage: Coverage }
// load.rs
pub struct Feature { /* existing */ #[serde(default)] pub evidence: Vec<TaskEvidence> }   // current completion + level of each done task
pub struct FeatureSummary { /* existing */ #[serde(default)] pub coverage: CoverageCounts }   // spec §5.3: the list returns the counts
```

`derive` keeps its signature and returns `Coverage::default()`; `load_feature` reads the plan's completions and the feature's confirmations and sets `derived.coverage` and `feature.evidence`. Evidence read warnings are appended to the plan's `warnings` (or the spec's when there is no plan).

Rules, exactly as the spec's tables: one row per entry of `spec.requirements`, in spec order. A task counts for a requirement when its current `covers` contains the id. A `done` task's level for that requirement is `task_level(completion)` only if the completion's `covers` snapshot contains the id, otherwise `Claimed`. The first matching row of §5.2 decides the state. `tasks` lists covering task ids in plan order. Ids in `covers` that are not in the spec are ignored.

- [ ] **Step 1: Write the failing tests** in `tests/coverage.rs` (build `Spec`/`Plan` values with small helper constructors):

```rust
#[test] fn no_covering_task_is_uncovered()
#[test] fn open_covering_task_is_planned()                       // one of two covering tasks still in_progress
#[test] fn done_without_evidence_is_claimed()
#[test] fn done_with_verified_commit_is_implemented()
#[test] fn done_with_passing_check_is_verified()
#[test] fn lowest_task_level_decides()                           // tasks Verified + Implemented → Implemented; + Claimed → Claimed
#[test] fn confirmation_beats_every_state()                      // confirmed + no task → Verified, confirmed == true
#[test] fn revoked_confirmation_falls_back_to_evidence()
#[test] fn covers_added_after_completion_is_claimed()            // snapshot ["FR-001"], task now covers [FR-001, FR-002] → FR-002 Claimed, FR-001 Verified
#[test] fn completion_of_a_reopened_task_is_ignored()            // task status todo with a Pass completion → Planned
#[test] fn unknown_requirement_ids_are_ignored()                 // covers ["FR-999"] → no row for it, no panic
#[test] fn feature_without_plan_is_all_uncovered()
#[test] fn counts_and_unverified_add_up()                        // 5 requirements, one per state → each count 1, unverified() == 4
```

and in `tests/feature_load.rs`: `load_feature_reads_evidence_and_confirmations`, `cached_feature_json_without_coverage_still_deserializes`, `summary_carries_coverage_counts`.

- [ ] **Step 2:** Run `cargo test --test coverage`. Expected: FAIL to compile.
- [ ] **Step 3:** Implement. Run `cargo test` once so `ts-rs` regenerates `web/src/lib/generated/`; commit the generated files.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS.
- [ ] **Step 5:** Commit: `feat(feature): derive requirement coverage from evidence`.

### TASK-009: Converge gate
- complexity: 3
- depends_on: [TASK-008]
- status: todo

Spec: §6.

**Files:**
- Modify: `src/feature/model.rs` (`ConvergeRound`), `src/feature/ops.rs` (`record_converge_op`), `src/feature/state.rs` (`StepFlag`, converge step), `src/mcp.rs` (`record_converge` result and description), wherever the converge list is written to frontmatter (`src/feature/write.rs`)
- Test: `tests/feature_ops.rs`, `tests/feature_state.rs`, `tests/mcp.rs`

**Interfaces — Produces:**

```rust
pub struct ConvergeRound { pub round: u32, pub gaps: u32, #[serde(default)] pub unverified: u32, pub at: String }
pub enum StepFlag { /* existing */ EvidencePending }
```

`record_converge_op` (same signature) computes `unverified` from a fresh `load_feature` of the folder inside the lock, stores it in the round, and sets status `Converged` only when `gaps == 0 && unverified == 0`, otherwise `Active`. Converge step: `Done` when the last round has `gaps == 0 && unverified == 0`; `Active` with flag `EvidencePending` when `gaps == 0 && unverified > 0`; `Active` when `gaps > 0`. A round read from old frontmatter has `unverified == 0`, so features converged before this version stay `Done` and their stored status is not recomputed.

The MCP `record_converge` result adds `unverified` and `open_requirements: [{ id, state, tasks, next }]` for every requirement not `Verified`, where `next` is one sentence chosen by state: uncovered → add a task that covers it; planned → finish its tasks; claimed or implemented → run a check and complete the task again with it, or ask the user to confirm it on the Coverage tab. Confirming the last requirement on the web does **not** change the status; the agent calls `record_converge` again.

- [ ] **Step 1: Write the failing tests:**

```rust
// tests/feature_ops.rs
#[test] fn zero_gaps_with_unverified_requirements_stays_active()   // round.unverified == 2, status Active
#[test] fn zero_gaps_and_all_verified_converges()
#[test] fn gaps_with_all_verified_stays_active()
#[test] fn confirming_the_last_requirement_does_not_change_status() // still Active until record_converge runs again → Converged
// tests/feature_state.rs
#[test] fn converge_step_flags_evidence_pending()
#[test] fn old_round_without_unverified_is_done()                   // frontmatter `{ round: 1, gaps: 0, at: … }`
// tests/mcp.rs
#[tokio::test] async fn record_converge_lists_open_requirements()
```

- [ ] **Step 2:** Run those test files. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS.
- [ ] **Step 5:** Commit: `feat(feature): converge only when every requirement is verified`.

### TASK-010: REST API for evidence and confirmation
- complexity: 3
- depends_on: [TASK-005, TASK-008]
- status: todo

Spec: §9.3, §4.2 (`confirmation`), §7.3 (web path).

**Files:**
- Modify: `src/feature/ops.rs`, `src/server/routes.rs`
- Test: `tests/api.rs`, `tests/feature_ops.rs`

**Interfaces — Produces:**

```rust
// feature/ops.rs
/// NotFound when `req_id` is not a requirement of the spec. Appends a confirmation, reindexes.
pub fn confirm_requirement_op(store: &Store, tax: &Taxonomy, paths: &Paths,
    feature_id: &str, req_id: &str, confirmed: bool) -> Result<Feature, OpError>;
```

- `GET /api/features/{id}`: unchanged shape; `feature.derived.coverage` and `feature.evidence` now carry the data. `GET /api/features` items carry `coverage` (the counts).
- `GET /api/plans/{id}`: response gains `evidence: TaskEvidence[]` (read from the plan's evidence file at request time; a plain plan has no cached copy).
- `PATCH /api/features/{id}/requirements/{req}` body `{"confirmed": true|false}` → `confirm_requirement_op`, returns the feature detail, sends `LiveEvent::FeatureChanged`. Goes through the existing guard (missing `X-Plan-Atlas` → 403). Unknown requirement or feature → 404. Invalid body → 400.
- `PATCH /api/plans/{id}/tasks/{task}` to `done`: already writes an empty `web` completion through TASK-004; additionally send `FeatureChanged` when the plan belongs to a feature.

- [ ] **Step 1: Write the failing tests** in `tests/api.rs`:

```rust
#[tokio::test] async fn feature_detail_includes_coverage_and_evidence()
#[tokio::test] async fn plan_detail_includes_task_evidence()
#[tokio::test] async fn confirming_a_requirement_marks_it_verified()        // PATCH true → state "verified", confirmed true
#[tokio::test] async fn revoking_a_confirmation_restores_the_derived_state()
#[tokio::test] async fn confirm_works_before_a_plan_exists()                // feature with spec only → 200, file <dir>/evidence/confirmations.jsonl
#[tokio::test] async fn confirm_unknown_requirement_is_404()
#[tokio::test] async fn confirm_without_header_is_403()
#[tokio::test] async fn closing_a_task_from_the_web_is_claimed()
```

- [ ] **Step 2:** Run `cargo test --test api`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS.
- [ ] **Step 5:** Commit: `feat(api): task evidence and requirement confirmation`.

### TASK-011: Coverage tab
- complexity: 4
- depends_on: [TASK-010]
- status: todo

Spec: §9.1 (including the text sketch), §5.2 (the limit that must be shown).

**Files:**
- Create: `web/src/lib/coverage.ts`, `web/src/lib/coverage.test.ts`, `web/src/components/CoverageView.svelte`, `web/src/components/CoverageView.test.ts`
- Modify: `web/src/lib/router.ts` (`FeatureTab` gains `'coverage'`), `web/src/pages/Feature.svelte` (tab list `['flow', 'coverage', 'spec', 'plan', 'checklist', 'docs']`, default stays `flow`), `web/src/lib/api.ts` if a `patch` helper for this route is missing, `web/src/locales/en.json`, `web/src/locales/vi.json`

**Interfaces — Produces:**

```ts
// coverage.ts
export const STATE_ORDER: ReqState[] = ['uncovered', 'claimed', 'planned', 'implemented', 'verified'];
export interface CoverageRow { req: Requirement; cov: ReqCoverage; tasks: TaskEvidenceLine[] }
export interface TaskEvidenceLine { taskId: string; lines: { label: 'observed' | 'declared'; text: string }[] }
/** Rows sorted by STATE_ORDER, then by requirement id. */
export function coverageRows(feature: Feature, plan: Plan | null): CoverageRow[];
/** One line per commit / check / observed edits of a completion; [] when the task has none. */
export function evidenceLines(e: TaskEvidence | undefined, t: Translate): TaskEvidenceLine['lines'];
```

Label rule: a commit with `verified`, a check with `result: 'pass'` and the observed-edits line are `observed`; an unverified commit and an `unobserved` check are `declared`. Check commands are rendered verbatim in a `<code>` element. A human confirmation shows its own line and the button reads Revoke; otherwise Confirm. No "confirm all" control.

`CoverageView` props: `{ feature: Feature; plan: Plan | null; onConfirm: (reqId: string, confirmed: boolean) => void; onOpenTask: (taskId: string) => void }`. It renders the summary bar with the counts, the table, and a fixed footnote with the meaning of "verified" from spec §5.2 (en and vi). Clicking a requirement id calls the existing `highlightRequirement` and switches to the Flow tab; clicking a task id calls `onOpenTask`. Reuse existing chips and CSS variables; no new colors outside `app.css`'s palette.

- [ ] **Step 1: Write the failing tests:**

```ts
// coverage.test.ts
it('sorts rows by state order, then id')
it('labels a verified commit and a passing check as observed')
it('labels an unverified commit and an unobserved check as declared')
it('returns no lines for a task without a completion')
// CoverageView.test.ts
it('shows the counts summary')                       // "7 / 12" from counts
it('renders each check command verbatim')            // `cargo test review || true` appears as text
it('prints observed/declared as words')
it('calls onConfirm(id, true) from Confirm and (id, false) from Revoke')
it('has no confirm-all button')
it('always shows the footnote about what verified means')
```

- [ ] **Step 2:** Run `cd web && npm test -- coverage CoverageView`. Expected: FAIL.
- [ ] **Step 3:** Implement; wire `onConfirm` in `Feature.svelte` to `PATCH /api/features/{id}/requirements/{req}` with a toast on error (as the checklist tick does).
- [ ] **Step 4:** Run `cd web && npm run check && npm test && npm run build && npm run size`. Expected: all pass, size ≤ 200 KB.
- [ ] **Step 5:** Commit: `feat(web): coverage tab with evidence and confirmation`.

### TASK-012: Evidence in the task panel, flow map and feature card
- complexity: 3
- depends_on: [TASK-011]
- status: todo

Spec: §9.2.

**Files:**
- Modify: `web/src/components/TaskPanel.svelte` (+ test), `web/src/components/FeatureFlow.svelte` (+ test), `web/src/lib/featureFlow.ts` and its fixture, `web/src/components/FeatureCard.svelte` (+ test), `web/src/pages/Plan.svelte` (pass the plan's `evidence`), locales

- Task panel: a section "Evidence" showing the task's level and `evidenceLines(...)` for the current completion; for a `done` task without one, the text "No evidence".
- Flow map: the Converge box lists each round as `gaps` and `unverified`; `EvidencePending` gets its own label. The "no task covers this requirement" marker reads `derived.coverage` (state `uncovered`) instead of recomputing from `plan.tasks`.
- Feature card: `<verified> / <total> verified` from the summary's `coverage` counts (total = sum of the five counts), hidden when the total is 0.

- [ ] **Step 1: Write the failing tests:**

```ts
// TaskPanel.test.ts
it('shows the evidence level and lines of a done task')
it('says "No evidence" for a done task without a completion')
// FeatureFlow.test.ts
it('shows gaps and unverified for each converge round')
it('labels the converge step when evidence is pending')
it('marks uncovered requirements from derived.coverage')
// FeatureCard.test.ts
it('shows verified/total requirements')
it('hides the counter when the spec has no requirements')
```

- [ ] **Step 2:** Run `cd web && npm test`. Expected: the new tests FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cd web && npm run check && npm test && npm run build && npm run size`. Expected: PASS.
- [ ] **Step 5:** Commit: `feat(web): evidence on tasks, the flow map and feature cards`.

### TASK-013: Skills, README, site, changelog
- complexity: 2
- depends_on: [TASK-005, TASK-009]
- status: todo

Spec: §10, limits in §5.2 and §7.2, positioning in §1.

**Files:**
- Modify: `assets/skills/atlas-implement/SKILL.md`, `assets/skills/atlas-converge/SKILL.md`, `assets/skill/SKILL.md.tmpl`, `README.md`, `README.vi.md`, `site/` (the page describing what setup installs), `CHANGELOG.md`
- Test: `tests/setup.rs`, `tests/assets.rs`

Content to write:

- `atlas-implement`: complete a task with `evidence` — commits made for it, and each check as the exact command that was run, not piped. If the call is refused because a check failed, fix and rerun; never drop the check to get past the refusal. With several tasks in parallel in one session, checks of all but the last started task will be unobserved.
- `atlas-converge`: step 2 reads `feature.derived.coverage` from `get_feature`; every requirement not `verified` is a gap to act on (run a check and complete the task again, add a task, or tell the user which requirements need confirming on the Coverage tab). "Loop and exit": the feature converges only when `gaps == 0` and `unverified == 0`; read `open_requirements` from the `record_converge` result.
- `plan-atlas` skill: a short paragraph that evidence on `complete_task` is optional but encouraged for plain plans.
- README en + vi: opening line and Features list reflect the positioning of §1 (propose wording; the user approves it in the PR); a section with the §5.2 state table; "what setup installs" lists six hook events; a "Limits" paragraph with the three known limits of §7.2 and the meaning of `verified` from §5.2; `plan-atlas task done` flags in the commands table; `evidence/` in the storage tree.
- CHANGELOG `[Unreleased]`: Added (evidence, coverage tab, confirmation, converge gate, new hook events, CLI flags), Changed (the hook no longer unlinks on completion; `converged` now requires verified requirements; upgrading adds two hook events at next launch).

- [ ] **Step 1:** Add or extend tests: `skills_mention_evidence` (`atlas-implement` contains `evidence`, `atlas-converge` contains `unverified`), and the existing skill-count test still expects 10.
- [ ] **Step 2:** Run `cargo test --test setup --test assets`. Expected: the new test FAILS.
- [ ] **Step 3:** Write the content.
- [ ] **Step 4:** Run `cargo test`. Expected: PASS.
- [ ] **Step 5:** Commit: `docs: evidence, coverage and the converge gate`.

### TASK-014: Whole-feature verification
- complexity: 2
- depends_on: [TASK-007, TASK-012, TASK-013]
- status: todo

Spec: §2 "Thất bại nếu", §11.

- [ ] **Step 1:** Run every CI gate from Global Constraints. Expected: all green.
- [ ] **Step 2:** Run `scripts/bench-memory.sh`. Expected: idle RSS ≤ 40 MB, binary ≤ 20 MB.
- [ ] **Step 3:** Add `tests/evidence_rebuild.rs::evidence_survives_deleting_the_database`: complete a task with a verified commit, delete the SQLite file, reopen the store and run a full scan → the feature's requirement is still `implemented`.
- [ ] **Step 4:** End-to-end by hand with `PLAN_ATLAS_HOME=$(mktemp -d)`: create a feature and plan through the MCP server or by placing files, run `plan-atlas task start` / `task done --commit <sha> --check "<cmd>"`, open the Coverage tab, confirm a requirement, call `record_converge` with 0 gaps before and after everything is verified. Note the result of each step in the PR description.
- [ ] **Step 5:** Walk the spec section by section and tick each requirement against the code; list anything not implemented or implemented differently under "Plan deviations" in the PR description. Walk each "Thất bại nếu" line and name the test that guards it.
- [ ] **Step 6:** Commit: `test: evidence survives an index rebuild`.

## 05. Risks & Rollback

- **Hook payload shape differs from the docs.** Mitigated by the defensive outcome rule in TASK-006 and by checking real payloads first. If a non-zero exit cannot be told apart at all, stop and ask (Source of truth).
- **`converged` becomes harder to reach.** Intended (§6). Features converged before this version keep their status; human confirmation is the way out for requirements that no command can check.
- **Exact command matching is strict.** Documented as a limit; errs toward under-crediting.
- **Hook changes in `settings.json` on upgrade.** Only when our hooks are already installed, with a backup; `uninstall-claude` removes all six.
- **Rollback:** the change is additive on disk. An older binary ignores `evidence/` (not Markdown), reads specs with an extra `unverified` key in converge rounds, and refuses to open a v5 database: delete the SQLite index file under `~/.plan-atlas` (it is rebuilt from the files). Check before release that 0.3.1 reads a spec whose converge rounds carry `unverified`; if it does not, say so in the CHANGELOG. Remove the two new hook events with `plan-atlas uninstall-claude` before downgrading, or the old binary simply ignores them (unknown events return early).
