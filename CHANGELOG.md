# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `scripts/showcase-bench.py` and `bench/showcase/`: Spec Kit and Plan Atlas on one feature with 8 open business rules, driven the way a person uses each (every Spec Kit command typed; one request to Plan Atlas) with a simulated product owner who answers only what is asked; scored with hidden acceptance tests and 12 mutants. Results in `docs/benchmarks/2026-12-showcase-speckit-vs-plan-atlas.md`; the README's Benchmarks section is now this showcase.

## [0.7.0] - 2026-12-09

### Changed

- **Smaller reads for analyze, checklist and converge.** `get_plan` takes `view: "compact"`: the `### TASK-NNN` sections under `04. Task Breakdown` keep their headings but not their bodies, which repeat `tasks[].body_md`. `get_feature` takes `view: "compact"`: the full feature with the compact plan. `record_converge` takes `view: "summary"`: `{feature_id, status, step, round, unverified, open_requirements}` instead of the whole feature. Every default stays `full`, unchanged. `atlas-analyze` and `atlas-converge` read the compact feature once and no longer call `get_plan` for the same plan again; `atlas-checklist` reads the compact feature; `atlas-converge` reads the full plan only when it has gaps to append with `update_plan`, and records the round with the summary view. The `plan-atlas` skill reads candidate features with the summary view and `get_requirements` when looking for a matching requirement. Measured in `docs/benchmarks/2026-12-token-diet.md` and the README's Benchmarks section.
- **Write tools can answer with a summary.** `create_feature`, `update_spec`, `set_track`, `write_doc` and `write_checklist` take `view: "summary"`: `{feature_id, project, title, kind, status, step, gate_open, track, plan_id, requirements (ids), needs_clarification, warnings, last_change, checklists (counts), docs (paths)}` instead of the whole feature they used to echo back (10–40 KB per call). The default stays `full`, unchanged. Every workflow skill passes it, and the `plan-atlas` skill says to.
- **Benchmarks for other models.** `scripts/token-bench.sh --before round2` measures one round against the previous skills. `scripts/e2e-bench.sh --flow full` runs analyze → implement → one converge round, `--provider deepseek` runs Claude Code against DeepSeek's Anthropic-compatible API, and `--provider openai` runs OpenAI models with a small agent loop (`scripts/agent-bench.py`) over the same MCP tools and skills.

## [0.6.0] - 2026-12-09

### Changed

- **Plan tables sort, newest first.** Every plan table opens with the newest plan on top (frontmatter date, then the id's number) and sorts by title, status or progress from the column headers or the sort menu; the choice is remembered per browser.
- **Project page tabs have distinct jobs.** *Overview* is the project's state: plan and task counts, open work, the five newest plans and the topics the project covers (each opens on the knowledge map). *Plans* lists every plan with search and status / no-spec filters. *Features* lists the specs.
- **Knowledge map rebuilt.** The force-directed graph of every plan is replaced by two views scoped to a project: *By topic* (one card per topic with its plans, newest first, and task progress) and *Linked plans* (only plans that declare `depends_on` / `extends` / `relates_to`, drawn as small dependency diagrams). Plans with no link are counted, not drawn. `d3-force` is no longer a dependency.
- **Flow diagram fits the page.** The plan Flow tab follows the diagram-design rules: orthogonal connectors with rounded elbows, one attach point per connector, flat boxes, the accent kept for the critical path. It runs left to right while the waves fit and otherwise top to bottom, splitting a wide wave over several lines under one label, so it reads by scrolling the page instead of a horizontal scrollbar; a switch forces either direction.

## [0.5.0] - 2026-12-04

### Added

- **Smaller reads for agents.** `get_feature` takes `view: "summary"`: the same `{feature, plan}` shape without section bodies, checklist items (counts only), document contents (paths only) or task bodies. The default stays `full`, unchanged. New read-only MCP tools `get_requirements` (the current text and coverage state of chosen `FR-`/`SC-` ids, with `unknown` ids listed) and `get_doc` (one design or task document, paths as in `write_doc`); 21 tools. `atlas-implement` reads each task's requirements with `get_requirements` instead of the whole feature, and `atlas-tasks` / `atlas-converge` use the summary view. `start_task` and `complete_task` also take `view: "summary"`: the started task with its description and the plan's progress, or the completed task's status, level, hints and progress, instead of the whole plan (default `full`, unchanged); `atlas-implement` and the `plan-atlas` skill ask for it. `get_requirements` with `ids: []` returns none (omit `ids` for all); `get_doc` refuses symlinked paths. Measured in `docs/benchmarks/2026-12-token-diet.md`.
- **Token benchmark.** `scripts/token-bench.sh` replays the tool calls the workflow skills make on a fixed feature, against a base revision and the working tree, and reports the size of every tool result per step (`examples/token_bench.rs`); `scripts/count-tokens.sh` counts them exactly with `count_tokens`; `scripts/e2e-bench.sh` runs the implement step with real Claude Code for both revisions and `scripts/session-tokens.sh` sums a session's usage per tool.

## [0.4.0] - 2026-12-04

### Added

- **Three ways in.** Every new plan starts from a spec: a feature (`create_feature`, then `create_plan` with `feature_id`), a fix plan (`create_plan` with `fixes`), or a small spec (`create_feature` with `kind: "small"`). The `plan-atlas` skill searches for a matching requirement first and asks the user before creating anything.
- **Small specs.** `create_feature` with `kind: "small"` writes a short spec (problem, 1–3 requirements, out of scope) as active with a confirmed track, skips clarify / checklist / analyze, and creates `plan.md` with one task covering every requirement, in the same call; the result carries `plan_id`. Warnings `small_spec_no_scope` and `small_spec_grew` (more than 3 requirements or 5 tasks). Specs carry `kind` (missing means `feature`); feature lists return it.
- **Fix plans.** `create_plan` with `fixes: ["FEAT-…/FR-…"]` writes a flat plan linked to requirements of one feature of the same project. Opening one revokes the manual confirmation of those requirements and moves a converged feature back to active. While it is open the requirements count as `planned`; its tasks count for them once done. `get_feature` returns `fix_plans`, each requirement's `fix_plans`, and plan lists and details return `fixes`. A fix plan pointing at a missing feature or requirement gets an `invalid_fixes` warning (database schema v6).
- **Spec change log.** Once a feature has a `plan.md`, `update_spec` takes a `reason` and appends a `changes` entry to the spec's front matter (time, reason, requirement ids added / removed / changed).
- **Resume.** A brief derived from the files, the evidence and the git repository: the project's open work, and for one item its position by story group, tasks in progress (with the handoff note path), the last done tasks, the next ready tasks, a truth check (claimed-only tasks, recorded commits gone from the repository, open requirements, spec changes since the last completion) and fixed instructions. Available as the MCP tool `resume` (19 tools), `plan-atlas resume [ID] [--project] [--json]`, and `GET /api/resume?project=&id=` (without the commit check).
- **Web.** The Coverage tab links each requirement's fix plans (marked *being fixed* while open) and shows when its text changed; Confirm is disabled while a fix plan is open. The Spec tab lists the changes after lock. A fix plan's page has a banner naming the requirements it fixes; plans with no spec are labelled and grouped apart on the project page; small specs are labelled. Feature pages show a **Continue** strip with the position, what to re-check and a **Copy prompt** button; project pages list the open work.
- Skills: the `plan-atlas` skill routes work through the three paths and calls `resume` first when the user asks to continue; `atlas-specify` has the small-spec template; `atlas-implement` re-reads the covered requirements before each task and writes `docs/handoff-<task>.md` when stopping halfway; `atlas-converge` runs converge for the feature a finished fix plan fixes.

- **Evidence for completed tasks.** `complete_task` (MCP) and `plan-atlas task done` accept evidence: the commits made for the task and each check command exactly as it was run. Plan Atlas looks the commits up in git, matches each check against the command results its hooks recorded since the task was started, labels every item observed or declared, and records the task's level (`claimed`, `implemented` or `verified`). A completion whose declared check last failed is refused. Evidence is appended to `evidence/<plan-id>.jsonl` next to the plan and survives rebuilding the index.
- **Requirement coverage.** Every `FR-…`/`SC-…` of a feature gets a state derived from evidence: `uncovered`, `planned`, `claimed`, `implemented` or `verified`. `get_feature`, the feature API and the feature list return it.
- **Coverage tab** on the feature page: each requirement with its state, covering tasks and their evidence, check commands shown verbatim, and a Confirm / Revoke button per requirement (`PATCH /api/features/{id}/requirements/{req}`, stored in `evidence/confirmations.jsonl`). The task panel shows a done task's evidence and level, the flow map shows unverified requirements per converge round, and feature cards show `verified/total`.
- **Converge gate.** `record_converge` returns `unverified` and `open_requirements` (state, covering tasks, next step for each).
- Hooks for `PostToolUse` and `PostToolUseFailure` (Bash only) record whether each command succeeded, storing a hash of the command, never its text or output (database schema v5).
- `plan-atlas task done` flags `--commit <sha>`, `--check "<command>"` (both repeatable) and `--note <text>`.

### Changed

- **Redesigned web UI.** A dark-first, technical look (light follows the OS) with Geist and Geist Mono, one blue accent and hairline rules. The workspace is scoped by project: a sidebar with a project switcher and the project's views (Overview, Features, Plans, Board, Map), a header with breadcrumbs, search and a live toggle, and a live-activity panel beside the page on wide screens. Every page uses one header frame; projects, features and plans are listed as tables; project pages have Overview / Features / Plans tabs (`#/project/<name>/features|plans`). The project website was redesigned to match.
- **Behavior change:** `create_plan` refuses a plan with neither `feature_id` nor `fixes`. Plans that already exist, and plans imported from files, are unchanged and can still be updated.
- **Behavior change:** `update_spec` requires a non-blank `reason` once the feature has a `plan.md`; nothing is written without one. Changed and removed requirements lose their manual confirmation.
- **Behavior change:** a requirement is no longer `verified` while a fix plan for it is open (even if it was confirmed by hand; confirming it is refused until the fix is done), and evidence recorded before the requirement's text last changed no longer counts for it.
- The hook no longer unlinks a session from its task when `complete_task` / `plan-atlas task done` runs; the task's sessions are unlinked once the task is actually done, so a refused completion keeps recording the reruns of its checks. `SessionEnd` still unlinks.
- A feature becomes `converged` only when a converge round finds 0 gaps **and** every requirement is `verified`; otherwise the converge step stays active with the `evidence_pending` flag.
- Upgrading: launching the new version adds the two new hook events to `~/.claude/settings.json` when setup was done before (a backup is written first). The `atlas-implement`, `atlas-converge` and `plan-atlas` skills explain evidence and the new gate.

## [0.3.1] - 2026-12-02

### Fixed

- The task board, plan pages and MCP task tools failed with `internal error: missing field 'covers'` for plans indexed by 0.2.0 or earlier. Plan data cached by older versions is read again, and the database (schema v4) re-indexes every plan file on the next launch.

## [0.3.0] - 2026-12-02

### Added

- **Spec-driven workflow.** Plan Atlas now guides work on a feature through specify, plan, tasks, implement and converge, with optional clarify, checklist and analyze steps chosen from signals in the spec. A feature is a folder in `~/.plan-atlas` holding `spec.md`, one `plan.md`, checklists, design documents and notes written during tasks. Adapted from [github/spec-kit](https://github.com/github/spec-kit) and [obra/superpowers](https://github.com/obra/superpowers) (both MIT). Small work stays a plain plan.
- 9 `atlas-*` step skills plus an updated `plan-atlas` skill, installed by `plan-atlas setup` and removed by `plan-atlas uninstall-claude`.
- 10 new MCP tools: `create_feature`, `update_spec`, `set_track`, `get_feature`, `list_features`, `write_doc`, `write_checklist`, `record_converge`, `get_constitution`, `update_constitution`; `create_plan` accepts `feature_id`.
- Feature page with **Flow**, **Spec**, **Plan**, **Checklists** and **Documents** tabs, a flow map of the workflow steps, checklist ticking and track confirmation on the web, and features on the project page and in search.
- Task fields `story`, `covers`, `converge` and `gap` in plans.
- Launching Plan Atlas updates already-installed Skills to the current version (it never installs them when setup was declined). Upgrading: run `plan-atlas setup` again if skills are missing.
- README (English and Vietnamese) and the project site explain what installing Plan Atlas sets up.

### Changed

- Specs, plans and notes are stored only in `~/.plan-atlas`; the Skill no longer asks Claude to write a copy into the repository.

## [0.2.0] - 2026-12-01

### Added

- **Flow** tab on the plan page (next to Document and Tasks): a left-to-right diagram of the plan's tasks built from `depends_on`. Tasks in the same column (wave) can run in parallel, unconnected tasks are listed as independent, and the longest chain (critical path) is drawn in bold. Boxes are colored by status, pulse while an agent works on them, and open the task panel on click. Dependency loops and dependencies on unknown tasks are reported without hiding the rest of the diagram.

## [0.1.1] - 2026-11-27

### Changed

- Package metadata: the homepage now points to the website (https://wik1ngst-1103.github.io/plan-atlas/), and keywords and categories were added for npm and crates.io.

## [0.1.0] - 2026-11-27

### Added

- Plan store: Markdown plans under `~/.plan-atlas/plans/<project>/` stay the source of truth; a SQLite (FTS5, accent-insensitive) index rebuilds from them, with a file watcher and import of `~/.claude/plans`.
- Local web UI (Svelte, English + Vietnamese): plan documents, task board, live activity feed, topic panel, knowledge map and global search.
- Claude Code integration: `plan-atlas setup` / `uninstall-claude`, MCP server, hook handler that records tool activity and links sessions to tasks, and the `task` CLI.
- Single binary with the web UI embedded (pre-compressed, served by `Accept-Encoding`); localhost-only server with Host and `X-Plan-Atlas` guards.
- Resource budget check (`scripts/bench-memory.sh`): idle RSS ≤ 40 MB with 1,000 plans, binary ≤ 20 MB.
- Release pipeline (cargo-dist): shell, PowerShell, Homebrew and npm installers for macOS, Linux and Windows.
- Project scaffold: `plan-atlas` CLI skeleton (`serve`, `mcp`, `hook`, `setup`, `uninstall-claude`, `import`, `task`), CI workflow and GitHub issue/PR templates.
- `plan-atlas import <file|folder>... [--project <name>]`: import Markdown plans from anywhere. Folders are searched recursively for `*.md` (hidden folders, `node_modules` and `target` skipped, at most 2,000 files). Without `--project`, a plan goes to its git repository's project, else to the project of the Claude session that wrote it, else to `unsorted`. Re-imports are idempotent and files already in the store are skipped.
- Web **Import plans** button: upload `.md` files or a whole folder from the browser into an existing, new or unsorted project (`POST /api/import`; at most 200 files, 2 MB each, 20 MB in total).
- Redesigned plan reading view: comfortable reading width, numbered sections, file-path headings, and an outline that highlights the current section (with a collapsible menu on phones).
- Project website, deployed to GitHub Pages.
