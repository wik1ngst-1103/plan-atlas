# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- **Evidence for completed tasks.** `complete_task` (MCP) and `plan-atlas task done` accept evidence: the commits made for the task and each check command exactly as it was run. Plan Atlas looks the commits up in git, matches each check against the command results its hooks recorded since the task was started, labels every item observed or declared, and records the task's level (`claimed`, `implemented` or `verified`). A completion whose declared check last failed is refused. Evidence is appended to `evidence/<plan-id>.jsonl` next to the plan and survives rebuilding the index.
- **Requirement coverage.** Every `FR-…`/`SC-…` of a feature gets a state derived from evidence: `uncovered`, `planned`, `claimed`, `implemented` or `verified`. `get_feature`, the feature API and the feature list return it.
- **Coverage tab** on the feature page: each requirement with its state, covering tasks and their evidence, check commands shown verbatim, and a Confirm / Revoke button per requirement (`PATCH /api/features/{id}/requirements/{req}`, stored in `evidence/confirmations.jsonl`). The task panel shows a done task's evidence and level, the flow map shows unverified requirements per converge round, and feature cards show `verified/total`.
- **Converge gate.** `record_converge` returns `unverified` and `open_requirements` (state, covering tasks, next step for each).
- Hooks for `PostToolUse` and `PostToolUseFailure` (Bash only) record whether each command succeeded, storing a hash of the command, never its text or output (database schema v5).
- `plan-atlas task done` flags `--commit <sha>`, `--check "<command>"` (both repeatable) and `--note <text>`.

### Changed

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
