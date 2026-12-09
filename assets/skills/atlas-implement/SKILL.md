---
name: atlas-implement
description: Use when executing the tasks of a Plan Atlas feature plan — implementing, coding or building the planned tasks one by one, alone or with subagents (superpowers executing-plans / subagent-driven-development). Checks the checklist gate first, marks tasks with start_task / complete_task, and saves notes and reports produced during a task with write_doc under docs/ instead of the repository.
---

# atlas-implement — execute the tasks

Spec-driven step (spec-kit `/implement`; superpowers executing-plans / subagent-driven-development). Keep those skills' discipline (TDD, verification, reviews); Plan Atlas only changes where things are tracked and stored.

Tools may be deferred: load them with ToolSearch (`select:mcp__plan-atlas__get_feature,mcp__plan-atlas__get_requirements,mcp__plan-atlas__get_doc,mcp__plan-atlas__get_plan,mcp__plan-atlas__start_task,mcp__plan-atlas__complete_task,mcp__plan-atlas__write_doc,mcp__plan-atlas__update_plan`).

## Checklist gate

1. Call `mcp__plan-atlas__get_feature` (`feature_id`, `view: "summary"`: outlines and counts, no bodies).
2. If `feature.derived.gate_open` is `false`, some checklist (including `requirements.md`) has unticked items. Show a table `Checklist | Total | Ticked | Open` from `feature.checklists` (`total`, `ticked`), then **stop and ask** whether to proceed anyway. Continue only on an explicit yes.
3. If analyze is enabled and `analysis.md` is missing or flagged stale, or it has unresolved CRITICAL findings (read it with `mcp__plan-atlas__get_doc`, `path: "analysis.md"`: the summary lists documents without their contents), say so and ask before continuing.

## Executing tasks

- Take tasks from `plan` in dependency order (`depends_on`), skipping tasks already `done`. The summary `plan` lists tasks without their descriptions: `start_task` returns the description of the task you start (`get_plan` with `view: "compact"` has them all if you need to look ahead). Tasks without mutual dependencies may run in parallel.
- Right before working on a task: `mcp__plan-atlas__start_task` (`plan_id`, `task_id`, `view: "summary"`), which returns the task with its description and the plan's progress.
- Before each task, call `mcp__plan-atlas__get_requirements` (`feature_id`, `ids` = the task's `covers`) for the exact current text of its requirements. Work from that text, not from memory: the spec may have changed since you last read it (`changed_at`). Do not call `get_feature` per task.
- Implement it, following the task's description, `covers` (the FR/SC ids it must satisfy) and the design docs. Write the failing test first when the project uses TDD.
- When it is finished **and verified** (tests pass): `mcp__plan-atlas__complete_task` (`plan_id`, `task_id`, `evidence`, `view: "summary"`) — see below.
- When dispatching a subagent, pass the task's model (explicit `model`/`effort`, otherwise the complexity default from the `plan-atlas` skill) and the effort in the prompt.
- If the plan turns out wrong, revise it with `mcp__plan-atlas__update_plan` (full Markdown) and tell the user.

## Completing a task with evidence

Plan Atlas derives each requirement's state from evidence, not from the fact that a task was closed. Pass `evidence` to `complete_task`:

- `commits`: the commits you made for this task (sha), if you committed.
- `checks`: every check command you ran for this task (tests, lint, build), **exactly as you ran it with the Bash tool, not piped** — `cargo test review`, not `cargo test review | tail`. A pipe reports the exit code of its last command, and a command that differs by one flag does not match.
- `note`: optional, one or two sentences for the reader.

The result's `level` says what Plan Atlas could check: `verified` (a declared check was seen passing since `start_task`), `implemented` (a verified commit or observed file edits) or `claimed` (nothing it could check). Read the `hints`.

If the call is **refused because a check failed**, the task stays `in_progress`: fix the problem, run the check again, then call `complete_task` again with the same checks. Never drop the check to get past the refusal.

Only commands run after `start_task`, in the session linked to the task, are observed. With several tasks in parallel in one session (subagents included: they share the session), the session is linked to the task started last, so the checks of all the other tasks come out `unobserved`. When evidence matters, run the checks of a task right after starting it, one task at a time.

## Documents produced during a task

Notes, investigation results, reports, decision records, API notes, review summaries — anything worth keeping — go to Plan Atlas, not the repository:

`mcp__plan-atlas__write_doc` (`feature_id`, `path: "docs/<name>.md"`, `markdown`, `task_id`, `step: "implement"`, `view: "summary"`), `<name>` matching `[a-z0-9][a-z0-9-]*`. Never write such files into the repo (for example `docs/superpowers/`). Source code, tests and the project's own docs that the task is meant to change are of course edited in the repo as usual.

## Stopping in the middle of a task

If you must stop while a task is still `in_progress` (the session ends, the context is about to run out, the user switches work), write a handoff note first: `mcp__plan-atlas__write_doc` with `path: "docs/handoff-<task-id>.md"` (e.g. `docs/handoff-TASK-015.md`), `task_id` set to that task, `step: "implement"` and `view: "summary"`, saying what is done, what remains, and what is uncertain. `resume` returns only the note's path, marked as the agent's own note, not verified fact. A fix plan has no feature folder: put the same content in the `note` of `complete_task` instead.

## Exit and next

- Done when every task in the plan is `done` (converge tasks included).
- Next: `atlas-converge`.
