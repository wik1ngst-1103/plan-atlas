<div align="center">

# Plan Atlas

**Everything your coding agent does traces back to a requirement in a spec, and carries evidence.**

[![CI](https://github.com/wik1ngst-1103/plan-atlas/actions/workflows/ci.yml/badge.svg)](https://github.com/wik1ngst-1103/plan-atlas/actions/workflows/ci.yml)
[![npm](https://img.shields.io/npm/v/plan-atlas)](https://www.npmjs.com/package/plan-atlas)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platforms](https://img.shields.io/badge/platforms-macOS%20%7C%20Linux%20%7C%20Windows-lightgrey)
[![Website](https://img.shields.io/badge/website-wik1ngst--1103.github.io%2Fplan--atlas-3b5bdb)](https://wik1ngst-1103.github.io/plan-atlas/)

**English** · [Tiếng Việt](README.vi.md)

</div>

<p align="center">
  <img src="docs/images/overview.png" alt="Plan Atlas overview: a sidebar with a project switcher, tables of projects, features and plans, and a live panel showing Claude and two subagents at work" width="900">
</p>

Plan Atlas keeps the specs, plans and evidence behind the work Claude Code does in your projects, and holds that work to two principles:

- **Work starts from a fixed spec.** A feature, a bug fix, a dependency bump: each starts from a spec you agreed to, and its plan, tasks, fixes and later sessions all trace back to the requirements in it.
- **Done is shown by evidence, not by the agent's word.** Each requirement gets a state derived from evidence (commits that exist, check commands seen passing, your own confirmation), not from the agent saying it is done.

While Claude works, Plan Atlas shows which task is in progress and what each subagent is doing, in plain language that non-developers can follow. When a session stops halfway, the next one asks Plan Atlas where the work stands instead of relying on memory. Everything runs on your machine from a single binary.

### Videos

<p align="center">
  <a href="https://wik1ngst-1103.github.io/plan-atlas/#film"><img src="docs/images/intro-preview.gif" alt="Intro film: one requirement goes from claimed with no evidence to verified, in the real Plan Atlas screens. Click to watch." width="900"></a>
</p>

<p align="center"><sub>Intro, 40 seconds, no sound. <a href="https://wik1ngst-1103.github.io/plan-atlas/#film">Watch it on the website</a> or download the <a href="site/assets/video/plan-atlas-intro.mp4">MP4</a>.</sub></p>

<p align="center">
  <a href="https://wik1ngst-1103.github.io/plan-atlas/#how-it-works"><img src="docs/images/workflow-video-poster.png" alt="Narrated explainer: the workflow Plan Atlas applies and its architecture. Click to watch." width="900"></a>
</p>

<p align="center"><sub>How it works, with voice, 2 min 18 s: the workflow and the architecture behind it. <a href="https://wik1ngst-1103.github.io/plan-atlas/#how-it-works">Watch on the website</a>, or download the MP4 in <a href="site/assets/video/plan-atlas-workflow-en.mp4">English</a> or <a href="site/assets/video/plan-atlas-workflow-vi.mp4">Vietnamese</a>.</sub></p>

## Contents

- [Features](#features)
- [Installation](#installation)
- [Getting started](#getting-started)
- [Usage](#usage)
- [What Plan Atlas sets up when you install it](#what-plan-atlas-sets-up-when-you-install-it)
- [Claude Code integration](#claude-code-integration)
- [Configuration](#configuration)
- [Plan format](#plan-format)
- [Benchmarks](#benchmarks)
- [Architecture](#architecture)
- [Security and privacy](#security-and-privacy)
- [Contributing](#contributing)
- [License](#license)

## Features

- **Central plan store.** Plans from every project live in one place, grouped by project. Plans already in `~/.claude/plans` are imported automatically, and plans stored anywhere else can be imported from a file or folder. Source files are never modified.
- **Every piece of work starts from a spec.** New features follow specify, plan, tasks, implement and converge, with optional clarify, checklist and analyze steps. A bug against an existing requirement becomes a fix plan that points at that requirement; smaller work gets a small spec of a few lines, created in one call together with its one-task plan. A new plan linked to no spec is refused. Specs, plans, checklists and the notes written during each task are stored together. See [the workflow it applies](#the-workflow-it-applies).
- **Evidence-based coverage.** Claude completes a task with the commits it made and the exact check commands it ran. Plan Atlas looks the commits up in git and matches each check against the command results its hooks saw, then labels every piece of evidence observed or declared. A Coverage tab shows each requirement as uncovered, planned, claimed, implemented or verified, and you can confirm one by hand. A feature converges only when every requirement is verified. See [Evidence and coverage](#evidence-and-coverage).
- **Bugs reopen the requirement they break.** While a fix plan is open, the requirement it fixes counts as planned, even if it was verified or confirmed by hand, and it becomes verified again only once the fix plan is done: from evidence, the fix's included, or from your confirmation.
- **Spec change log.** Once a feature has a plan, changing its spec needs a reason. Each change is logged with the requirements it added, removed or changed, and evidence older than a requirement's last change no longer counts for it.
- **Continue where the last session stopped.** `resume` (an MCP tool, a command, and a strip on the feature page) works out from the files and the evidence which work is open, which task comes next, and what needs checking again: tasks that are only claimed, recorded commits that are gone, spec changes since the last completed task.
- **Feature flow map.** A Flow tab for each feature shows the current workflow step, the documents each step produced and the converge rounds. Tick checklist items and confirm the proposed steps on the web.
- **Plans as documents.** A consistent structure (Overview, Requirements & Scope, Technical Analysis, Task Breakdown, Risks & Rollback) with a section outline that follows your reading position.
- **Task tracking.** Each task carries a status, a complexity score from 1 to 5 and a recommended model and effort level. Update tasks from a board by drag and drop.
- **Flow view.** Each plan has a Flow tab showing which tasks depend on each other, which can run in parallel and the critical path. The diagram fits the page width: left to right while it fits, otherwise top to bottom, with no horizontal scrollbar.
- **Workspace by project.** Pick a project in the sidebar switcher and every view (overview, features, plans, board, map) is that project's; *All projects* gathers them. Projects, features and plans are listed as tables, so hundreds of plans stay readable. Plan tables open newest first and sort by title, status or progress; your choice is remembered in the browser.
- **Live activity.** A panel beside the page shows which task Claude is working on and what each subagent is doing, grouped by project and plan, while you keep reading. Raw tool calls are available on demand.
- **Knowledge map.** Topics come from a shared, editable taxonomy. *By topic* shows one card per topic with its plans and task progress; *Linked plans* draws only the plans that declare `depends_on`, `extends` or `relates_to`, as small dependency chains.
- **Search.** Full-text search across plans, tasks and topics, insensitive to diacritics.
- **Bilingual interface.** English and Vietnamese, selected from the browser language and switchable at the bottom of the sidebar. Dark by default; light follows your system setting.
- **Lightweight.** A single binary of about 9 MB that uses roughly 16 MB of memory at idle with 1,000 plans.

## Installation

> Prebuilt packages are published starting with v0.1.0.

| Platform | Command |
|---|---|
| macOS, Linux | `curl --proto '=https' --tlsv1.2 -LsSf https://github.com/wik1ngst-1103/plan-atlas/releases/latest/download/plan-atlas-installer.sh \| sh` |
| Windows (PowerShell) | `powershell -ExecutionPolicy Bypass -c "irm https://github.com/wik1ngst-1103/plan-atlas/releases/latest/download/plan-atlas-installer.ps1 \| iex"` |
| Homebrew | `brew install wik1ngst-1103/tap/plan-atlas` |
| npm | `npm install -g plan-atlas` |

Install globally. Running through `npx` is not supported, because Claude Code needs a stable path to the binary.

<details>
<summary>Build from source</summary>

Requires Rust 1.89 or later and Node.js 22 or later. The web interface is compiled into the binary.

```sh
git clone https://github.com/wik1ngst-1103/plan-atlas.git
cd plan-atlas
(cd web && npm ci && npm run build)
cargo build --release
# binary: target/release/plan-atlas
```

</details>

## Getting started

```sh
plan-atlas
```

On first launch, Plan Atlas:

1. offers to connect to Claude Code (see [Claude Code integration](#claude-code-integration)),
2. imports existing plans from `~/.claude/plans`,
3. opens the interface at `http://127.0.0.1:7420`.

Running the command again while Plan Atlas is already running opens a new browser tab instead of starting a second instance.

## Usage

### Commands

| Command | Description |
|---|---|
| `plan-atlas` | Start the application and open the browser. Options: `--port <n>`, `--no-open`. |
| `plan-atlas setup [--yes]` | Connect Plan Atlas to Claude Code. |
| `plan-atlas uninstall-claude [--yes]` | Remove everything `setup` added. Other settings are left untouched. |
| `plan-atlas import [PATH]... [--project <name>]` | Import plans. Without a path, imports `~/.claude/plans`. |
| `plan-atlas task start\|done <plan-id> <task-id>` | Update a task's status from the command line. |
| `plan-atlas task done <plan-id> <task-id> [--commit <sha>]... [--check "<command>"]... [--note <text>]` | Complete a task with evidence; prints the level it reached (`claimed`, `implemented`, `verified`). |
| `plan-atlas resume [ID] [--project <name>] [--json]` | Show where the open work stands and what to do next, as text or JSON. Without `ID`, lists the project's open work. For agents without the Plan Atlas skills. |
| `plan-atlas mcp` | Run the MCP server over stdio. Started by Claude Code. |
| `plan-atlas hook` | Handle a Claude Code hook event. Invoked by Claude Code. |

### Importing plans

Plans kept outside `~/.claude/plans` can be imported from the interface or the command line. Imports are idempotent: importing an unchanged file again has no effect.

- **Interface:** select **Import plans** at the bottom of the sidebar, choose Markdown files or a folder, select a target project and confirm.
- **Command line:**

  ```sh
  plan-atlas import ~/notes/plans --project my-app
  ```

  Folders are searched recursively for `*.md` files. Hidden directories, `node_modules` and `target` are skipped. Without `--project`, each plan is assigned to the Git repository that contains it, then to the project of the Claude Code session that wrote it, and otherwise to `unsorted`.

## What Plan Atlas sets up when you install it

Installing the binary and running `plan-atlas setup` (offered on first launch) does three things in Claude Code, and nothing else:

| What | Where | What it is for |
|---|---|---|
| **10 Skills** | `~/.claude/skills/plan-atlas/` and `~/.claude/skills/atlas-*/` | `plan-atlas` is the coordinating skill; nine `atlas-*` skills guide one workflow step each |
| **Hooks, 6 events** | `~/.claude/settings.json` (timestamped backup first, existing hooks kept) | `PreToolUse`, `SubagentStart`, `SubagentStop`, `SessionEnd`: show live what Claude and each subagent do; `PostToolUse` and `PostToolUseFailure` (Bash only): record whether each command succeeded, as evidence for the task in progress |
| **MCP server, 21 tools** | `claude mcp add --transport stdio --scope user plan-atlas -- plan-atlas mcp` | The only way Claude writes plans, specs and notes; it never writes into `~/.plan-atlas` directly |

The 21 MCP tools:

- **Plans:** `list_plans`, `search_plans`, `get_plan`, `get_taxonomy`, `create_plan`, `update_plan`
- **Tasks:** `start_task`, `complete_task`
- **Features:** `create_feature`, `update_spec`, `set_track`, `get_feature`, `get_requirements`, `get_doc`, `list_features`, `write_doc`, `write_checklist`, `record_converge`
- **Constitution:** `get_constitution`, `update_constitution`
- **Continuing work:** `resume`

### The workflow it applies

The workflow adapts [github/spec-kit](https://github.com/github/spec-kit) (spec-driven development: spec, plan, tasks, `US`/`FR`/`SC`/`CHK` codes, checklists that test the requirements text) and the way [obra/superpowers](https://github.com/obra/superpowers) asks questions and verifies work. The `atlas-*` skills tell Claude to keep the superpowers question-and-answer style, but to save every spec, plan and document in Plan Atlas instead of in your repository.

Every piece of work starts from a spec, by one of three paths. Before creating anything, Claude looks for a requirement that matches the work (`list_features`, `search_plans`), tells you which path it proposes ("this matches `FEAT-shop-003/FR-002`" or "no requirement matches, I'll write a small spec"), and waits for your yes:

| Work | Path | Created with |
|---|---|---|
| New behavior users can see, or work with several steps | **Feature**: the full workflow below | `create_feature`, later `create_plan` with `feature_id` |
| Fixing behavior that departs from a requirement already in a spec | **Fix plan** | `create_plan` with `fixes: ["FEAT-shop-003/FR-002"]` |
| Everything else: a bug where no requirement exists yet, config, a dependency bump, cleanup | **Small spec** | `create_feature` with `kind: "small"` |

`create_plan` with neither `feature_id` nor `fixes` is refused, plans from Claude Code's plan mode included: after you approve one, Claude picks its path and then registers it. Plans imported from files stay as they are, labelled *No spec*.

A feature goes through these steps:

<p align="center"><img src="docs/images/workflow.png" alt="The feature workflow: specify, plan, tasks, implement and converge always run; clarify, checklist and analyze run only when the spec calls for them; converge sends each gap back to implement as a new task until none remain and every requirement is verified." width="900"></p>

The five steps in the top row are the **short path**, always used for a feature. Three steps are optional and are switched on by signals in the spec; Claude proposes them with a reason, and you confirm on the web or in chat before the plan step starts:

| Optional step | Switched on when |
|---|---|
| clarify | the spec still has `[NEEDS CLARIFICATION]` markers or vague scope (asks up to 5 questions, one at a time) |
| checklist | it touches security, API, UI, performance or data (one checklist per domain, "unit tests for the requirements text") |
| analyze | 2 or more user stories, more than about 15 tasks, or the project has a constitution (read-only consistency report) |

A project can also have a **constitution** (core principles and governance, once per project) that the workflow checks against. It is optional and not part of the per-feature flow.

**Converge** compares the finished work with the spec and plan. Each gap becomes a new task (`converge`, `gap`, `covers` fields); implement and converge repeat until a round finds 0 gaps **and** every requirement is `verified` (see below). The checklists gate implement: if any are not fully ticked, Claude stops and asks before going on.

**Small specs.** A small spec is a problem paragraph, one to three requirements and an *Out of scope* list. Claude shows it to you in chat; once you agree, the work takes four calls: `create_feature` with `kind: "small"` (the spec is written active, the optional steps are skipped, and a plan with one task covering every requirement is created), `start_task`, `complete_task` with evidence, and `record_converge`. A small spec with more than 3 requirements or 5 tasks gets a warning suggesting a full feature.

**Bugs.** When a bug breaks a requirement that already exists, Claude opens a fix plan naming it (`fixes`). The requirement drops to `planned` (your confirmation of it is revoked, and a converged feature becomes active again) and stays there while the fix plan is open; it cannot be confirmed by hand in that time. Once the fix plan is done, its tasks count for the requirement it fixes next to the tasks that already covered it, so the requirement becomes `verified` again when all of them are (or when you confirm it), and Claude then runs converge for the feature again:

<p align="center"><img src="docs/images/bug-fix.svg" alt="Fixing a bug against a requirement: a verified requirement drops to planned when a fix plan naming it opens, becomes verified again when the fix tasks are done with evidence, and the feature then runs converge again." width="900"></p>

**Spec changes.** Before a feature has a plan, its spec changes freely. After that, `update_spec` needs a `reason`. The change is logged in the spec (time, reason, and the requirements added, removed or changed); changed and removed requirements lose your confirmation, and evidence recorded before a requirement's last change no longer counts for it.

**Continuing across sessions.** When you say "continue" in a new session, Claude calls `resume` before anything else. It lists the open work (open fix plans, and features and small specs not yet converged, most recently active first) and, for the one you pick, gives the position (`Group 3/5 · TASK-015 · 14/32 tasks`), the tasks in progress, the next tasks whose dependencies are done, the last tasks completed with their evidence level, and a truth check: done tasks that are only `claimed`, commits recorded as verified that the repository no longer has, open requirements and spec changes since the last completed task. Everything in it comes from the files, the evidence and the git repository. A task stopped halfway can leave a handoff note (`docs/handoff-<task>.md`); `resume` returns only its path, marked as the agent's own note rather than checked fact.

### Evidence and coverage

When Claude completes a task it can pass evidence: the commits it made and each check command (tests, lint, build) exactly as it ran it. Plan Atlas checks what it can and labels each item **observed** (seen by Plan Atlas: a commit found in the repository, a check command its hook saw succeed since the task was started) or **declared** (stated by the agent, not checked). If the last observed run of a declared check failed, the completion is refused and the task stays in progress. The result is appended to a file next to the plan, so it survives rebuilding the index.

A completed task reaches one of three levels: `verified` (a declared check was seen passing), `implemented` (a verified commit or observed file edits) or `claimed` (nothing could be checked). Each requirement (`FR-…`, `SC-…`) gets a state from the tasks that cover it; the first matching row wins:

| State | When | What it means |
|---|---|---|
| `planned` | a fix plan for it is open | it is being fixed, whatever its state was before |
| `verified` | you confirmed it on the Coverage tab | a person confirmed it |
| `uncovered` | no task covers it | nobody plans to do it yet |
| `planned` | a covering task is not done | work in progress |
| `claimed` | every covering task is done, one of them only `claimed` | the agent says it is done; nothing was checked |
| `implemented` | every covering task is done, the lowest level is `implemented` | real changes, no check seen |
| `verified` | every covering task is done and `verified` | a check passed while the work was done |

A completion recorded before a requirement's text last changed does not count for that requirement: the task is `claimed` for it until it is completed again. The tasks of a fix plan count for the requirements it fixes.

`claimed` is what other tools call "done". A feature becomes `converged` only when a converge round finds 0 gaps and every requirement is `verified`.

**Limits.** `verified` means "a check command named by the agent ran successfully while a task covering this requirement was being done". It does not prove the software is correct, so check commands are always shown verbatim for you to judge (a command ending in `|| true` always passes). Also:

- A piped command (`cargo test | tail`) reports the exit code of its last command, so the skills ask Claude to run checks without pipes.
- Checks match the exact text: declaring `cargo test` after running `cargo test --lib` gives `unobserved`. Commands run before the task was started are not recorded.
- A session is linked to one task at a time. When one session works on several tasks in parallel, commands are recorded for the task started last, and the other tasks' checks come out `unobserved`. The error is always towards recording too little, never towards recording something that did not happen.

Other agents can use the MCP server or the `plan-atlas task done` flags; without the hooks, evidence stops at declared checks and verified commits.

### Where everything is stored

Only in `~/.plan-atlas`. Plan Atlas writes nothing into your project repositories, and it keeps no copies there. Back up `~/.plan-atlas` yourself if you need to.

```
~/.plan-atlas/plans/<project>/
  constitution.md                  optional, one per project
  2026-11-20-old-plan.md           an imported plan with no spec, unchanged
  2026-12-04-fix-review-limit.md   a fix plan: `fixes: [FEAT-…/FR-…]` in its front matter
  003-product-reviews/             a feature: the folder contains spec.md
    spec.md                        user stories, FR-001…, SC-001…, Clarifications, change log
    plan.md                        the feature's one plan, tasks inside
    research.md  data-model.md  quickstart.md  contracts/*.md
    checklists/<domain>.md         requirements.md, security.md, api.md, ui.md, ...
    analysis.md                    report of the analyze step
    docs/*.md                      notes and reports written while doing a task, handoff notes
    evidence/confirmations.jsonl   requirements you confirmed or revoked on the web
    evidence/<plan-id>.jsonl       completion evidence of the feature plan's tasks
  014-bump-axum/                   a small spec: spec.md (`kind: small`) and a one-task plan.md
  evidence/<plan-id>.jsonl         completion evidence of a fix plan's or imported plan's tasks
```

Markdown files stay the source of truth; the SQLite index can be deleted and rebuilt. Plans you already have keep their ids, paths and content.

### In the web app

The sidebar holds the project switcher and the views of the chosen project: **Overview** (open work, features, plans), **Features**, **Plans**, **Task board** and **Knowledge map**. The header has breadcrumbs, search (`/`) and a switch for the live-activity panel, which stays beside the page on screens 1280 px and wider and opens as a drawer on smaller ones. Every page starts with the same header: title, a line of facts, then its tabs.

<p align="center">
  <img src="docs/images/feature-flow.png" alt="The Flow tab of a feature: one box per workflow step with the documents it produced, and the step to confirm the track" width="900">
</p>

A feature page has the tabs **Flow**, **Coverage**, **Spec**, **Plan**, **Checklists** and **Documents**. The Flow tab is a map of the workflow: which step the feature is in now, which steps are done, skipped or waiting, the documents each step produced (documents written during a task hang under that task), the converge rounds and their gaps. Click a requirement code such as `FR-003` to highlight the tasks that cover it; requirements no task covers are marked. The Coverage tab lists every requirement with its state, the covering tasks and their evidence labelled observed or declared, with check commands shown verbatim. A requirement also lists the fix plans pointing at it (marked *being fixed* while open) and the date its text last changed; the Spec tab lists the changes made after the spec was locked.

A feature that is not converged shows a **Continue** strip below its tabs: the position line, what needs checking again, the open fix plan to do first, and a **Copy prompt** button that copies a sentence such as `Continue FEAT-shop-003 in Plan Atlas` to paste into your agent. A project page has the tabs **Overview**, **Plans** and **Features**. *Overview* is the project's state: plan and task counts, the open work (**In progress**), the five newest plans and the topics the project covers, each opening on the knowledge map. *Plans* lists every plan with search, status and no-spec filters, and sorting; plans with no spec are listed separately. A fix plan's page names the requirements it fixes, linking to them on the feature's Coverage tab, and small specs carry a *Small spec* label.

<p align="center">
  <img src="docs/images/project-plans.png" alt="The Plans tab of a project: search, status filters and a sort menu above a table of plans, newest first, with status, progress and topics" width="900">
</p>

<p align="center">
  <img src="docs/images/coverage.png" alt="The Coverage tab: each requirement with its state, the tasks that cover it, their evidence and a Confirm button" width="900">
</p>

A plan's **Flow** tab draws its tasks in waves: tasks in the same wave can run in parallel, and the accent colour marks the critical path. It runs left to right while the waves fit and otherwise top to bottom, splitting a wide wave over several lines; a switch forces either direction. The **Knowledge map** has two views of the chosen project: *By topic*, one card per topic with its plans (newest first) and task progress, and *Linked plans*, the chains of plans that declare links to each other. Plans with no link are counted, not drawn.

<p align="center">
  <img src="docs/images/plan-flow.png" alt="The Flow tab of a plan: ten tasks drawn in five waves from top to bottom, connectors between dependent tasks, the critical path in the accent colour" width="900">
</p>

<p align="center">
  <img src="docs/images/map.png" alt="The knowledge map by topic: one card per topic with its plans, newest first, and a bar of the tasks done" width="900">
</p>

<p align="center">
  <img src="docs/images/plan-document.png" alt="A plan read as a document: facts, topics, the plan it depends on, numbered sections and an outline that follows the reading position" width="900">
</p>

A few quick actions are available, and nothing else is editable on the web:

- tick checklist items (written straight into the file),
- confirm or revoke one requirement on the Coverage tab (there is deliberately no "confirm all", and no confirming while a fix plan for it is open),
- confirm or adjust the optional steps Claude proposed,
- change a task's status.

Answering clarify questions stays in the Claude Code conversation.

### Credits

The workflow, its step names, the `US`/`FR`/`SC`/`CHK` codes and the checklist idea come from [github/spec-kit](https://github.com/github/spec-kit); the brainstorm-spec-plan-execute-verify discipline comes from [obra/superpowers](https://github.com/obra/superpowers). Both are MIT-licensed, and the skills credit them as sources. Thank you to both projects.

## Claude Code integration

`plan-atlas setup` makes three changes to your Claude Code configuration:

| Change | Location |
|---|---|
| Installs 10 Skills: `plan-atlas` tells Claude where and how to write plans and specs, and nine `atlas-*` skills guide the workflow steps | `~/.claude/skills/plan-atlas/`, `~/.claude/skills/atlas-*/` |
| Adds hooks for `PreToolUse`, `SubagentStart`, `SubagentStop`, `SessionEnd`, and for `PostToolUse` and `PostToolUseFailure` with the `Bash` matcher | `~/.claude/settings.json` (a timestamped backup is written first; existing hooks are preserved) |
| Registers the MCP server | `claude mcp add --transport stdio --scope user plan-atlas -- plan-atlas mcp` |

With the integration in place, Claude creates plans through the MCP server, records task progress, and links related plans. Plans written in Claude Code's plan mode are registered after you approve them, through one of the three paths. To revert all changes, run `plan-atlas uninstall-claude`.

**Upgrading:** when the Skills are already installed, launching a new version of `plan-atlas` updates them in place, and adds any hook events the new version needs (a backup of `settings.json` is written first). Run `plan-atlas setup` again if skills are missing.

## Configuration

| Setting | Default | Override |
|---|---|---|
| Data directory | `~/.plan-atlas` | `PLAN_ATLAS_HOME` environment variable |
| Port | `7420`, falling back up to `7430` | `--port` or `PLAN_ATLAS_PORT` |
| Claude Code directory | `~/.claude` | `CLAUDE_CONFIG_DIR` |
| Interface language | Browser language (English or Vietnamese) | EN / VI switch at the bottom of the sidebar |
| Topic taxonomy | `~/.plan-atlas/taxonomy.toml` | Edit the file, then run `plan-atlas setup` to update the Skill |

## Plan format

Plans are Markdown files with YAML front matter. Claude creates them through the MCP server, so writing them by hand is rarely necessary. Manual edits are supported: files are re-indexed on save, and structural problems appear as warnings in the interface rather than errors.

<details>
<summary>Example</summary>

```markdown
---
id: PLAN-auth-gateway-001
project: auth-gateway
title: Migrate sessions to JWT + RBAC
tags: [type/feature, domain/security, tech/jwt]
related:
  - { to: PLAN-auth-gateway-000, type: depends_on }
created: 2026-11-20
---
## 01. Overview
## 02. Requirements & Scope
## 03. Technical Analysis
### Current Architecture
### Existing Problems
### Proposed Architecture
## 04. Task Breakdown
### TASK-001: Authentication Service
- complexity: 4
- model: opus
- effort: medium
- status: todo
- tags: [tech/jwt]

Description and acceptance criteria.
## 05. Risks & Rollback
```

Supported relation types: `depends_on`, `extends`, `relates_to`. Task statuses: `todo`, `in_progress`, `review`, `done`.

A feature's `plan.md` uses the same format, plus optional task fields written by the workflow:

```markdown
### TASK-011: Limit comment length
- story: US1
- covers: [FR-002, SC-001]
- converge: 1
- gap: partial
```

`story` links a task to a user story, `covers` lists the requirement and success-criteria codes it satisfies, and `converge` (round number) and `gap` (`missing`, `partial`, `contradicts` or `unrequested`) mark tasks created by a converge round.

A fix plan is a flat plan with `fixes` in its front matter. The server writes it, and `update_plan` keeps it:

```markdown
---
id: PLAN-shop-021
project: shop
title: Fix the review length limit
fixes: [FEAT-shop-003/FR-002]
---
```

A spec's front matter is managed by the server as well. Next to `id`, `status` and `track` it carries `kind: small` for a small spec (no `kind` means a full feature) and, once the spec is locked, its change log:

```yaml
changes:
  - at: 2026-12-05T09:12:00+07:00
    reason: Limit cut to 1000 characters
    added: []
    removed: []
    changed: [FR-002]
```

</details>

## Benchmarks

Measured 2026-12-09; the full data, scoring code and commands to reproduce them are in [`docs/benchmarks/`](docs/benchmarks/).

### Plan Atlas against a plain session, Spec Kit and superpowers

Every run gets the same input: a copy of the same small Python repository ([`bench/compare/fixture`](bench/compare/fixture)), the same feature request ([`bench/compare/request.md`](bench/compare/request.md)) and the same instruction to work to the end without asking. The only difference is one sentence naming the method, and each method is installed into the run's repository only. Runs happen inside Claude Code: 6 of Plan Atlas and 2 of each other method, per model.

**Completeness** (out of 100): 21 hidden acceptance tests the agent never sees (50 points), how many of 10 deliberately broken implementations the agent's own tests catch (25), the agent's own test suite passing (10), and a written spec, plan and task list (15). **Overall** = 0.6 × completeness + 0.4 × token efficiency (completeness per weighted token, relative to the best method).

| method | Opus 5.5: completeness | Opus 5.5: cost | DeepSeek V4.1 Flash: completeness | DeepSeek: weighted tokens | overall (Opus / DeepSeek) |
|---|---:|---:|---:|---:|---:|
| plain Claude Code | 85.0 | $0.25 | 83.8 | 66,933 | 91.0 / 90.2 |
| Spec Kit 1.4.10 | 100.0 | $0.86 | 100.0 | 257,738 | 72.7 / 72.4 |
| Plan Atlas | 100.0 | $1.00 | 100.0 | 355,865 | 69.5 / 69.0 |
| superpowers 7.0.2 | 96.2 | $0.93 | 98.8 | 437,202 | 68.8 / 66.5 |

Medians. Weighted tokens = input + 1.25 × cache write + 0.1 × cache read + 5 × output.

- Every run passed all 21 hidden tests: on a small, precise request the model alone gets the behavior right, and a plain session is by far the cheapest.
- Spec Kit scored 100 in every run and Plan Atlas in all but one (97.5, its tests missed one broken version): a spec, plan and task list, and tests that caught the broken versions. superpowers missed one or two broken versions in three of four runs.
- Plan Atlas ranks third on both models. It takes the most turns of the workflows (Opus 35–50, DeepSeek 52–72), which is what drives its cost. What it adds and this benchmark does not score: evidence-based coverage, resuming across sessions, and the web app. Details and limits: [compare-methods](docs/benchmarks/2026-12-compare-methods.md).

### Fewer tokens in this release

Two changes: read-only steps read a compact plan once and `record_converge` returns a summary, and the write tools (`create_feature`, `update_spec`, `set_track`, `write_doc`, `write_checklist`) answer with a summary instead of the whole feature.

The whole workflow from a feature request (same input as above), Plan Atlas before and after these changes, medians:

| model | Plan Atlas tool output | weighted tokens | cost |
|---|---:|---:|---:|
| Claude Opus 5.5 | 59,262 → 19,744 B (−67%) | 349,584 → 284,329 (−19%) | $1.25 → $1.00 (−20%) |
| DeepSeek V4.1 Flash | 157,386 → 57,678 B (−63%) | 505,189 → 355,865 (−30%) | – |

Every run kept all 21 hidden tests passing. The compact reads alone, on a seeded feature (analyze → implement 3 tasks → one converge round, 3 runs each), also tried with OpenAI gpt-5 through a small agent loop over the same tools and skills:

| model | Plan Atlas tool output | weighted tokens |
|---|---:|---:|
| Claude Opus 5.5 | −33% | −8% |
| DeepSeek V4.1 Flash | −26% | −11% |
| OpenAI gpt-5 | −4% | +4% (noise) |

Replaying the tool calls of the whole workflow on a 20-task feature: 102,509 → 68,489 estimated tokens for the write summaries, and −91% against the workflow before the first token diet (0.4.0). Details: [token diet](docs/benchmarks/2026-12-token-diet.md).

## Architecture

<p align="center"><img src="docs/images/architecture.svg" alt="Plan Atlas architecture: Claude Code talks to plan-atlas mcp over MCP stdio and to plan-atlas hook through hooks; both feed the SQLite index, a file watcher keeps it in step with the Markdown plans in ~/.plan-atlas/plans, and plan-atlas server on 127.0.0.1 reads it and streams updates to the browser over SSE. The three plan-atlas parts are one Rust binary." width="900"></p>

- A single Rust binary provides the web server, MCP server, hook handler and installer. The Svelte interface is embedded in it.
- Markdown files are the source of truth. The SQLite database is an index that can be deleted and rebuilt at any time.
- Live updates reach the browser over Server-Sent Events.
- A feature is a folder (`NNN-name/`) containing `spec.md`; its `plan.md` is indexed as a normal plan, and the other Markdown files (checklists, documents) get their own readers. Step status on the Flow map is derived from the files, never stored separately.

## Security and privacy

- No telemetry. The server listens only on `127.0.0.1` and makes no outbound connections.
- Requests are rejected unless the `Host` header names the local server, which protects against DNS rebinding. Write requests also require a custom header.
- Plan content is sanitized before rendering.
- For Bash commands the hook stores only whether the command succeeded and a hash of its text, never the command itself or its output, because commands can contain tokens.
- The hook handler is designed never to interfere with Claude Code: it always exits with code 0, prints nothing and finishes within 200 ms.

To report a vulnerability, see [SECURITY.md](SECURITY.md).

## Contributing

Contributions are welcome, including code, translations, taxonomy topics, documentation and bug reports. See [CONTRIBUTING.md](CONTRIBUTING.md) for the development setup and guidelines. All participants are expected to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Roadmap

- Run as a background service (launchd, systemd, Windows service)
- Per-task cost and token usage
- Export a plan as a shareable static page
- Additional interface languages

## License

Released under the [MIT License](LICENSE).
