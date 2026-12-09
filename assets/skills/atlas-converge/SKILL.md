---
name: atlas-converge
description: Use when every task of a Plan Atlas feature is done and you must check the finished work against the spec and plan before calling it complete — verification, final review, "is it done?", gap analysis. Gaps become new converge tasks via update_plan, the round is recorded with record_converge, and implement → converge repeats until a round finds 0 gaps and every requirement is verified.
---

# atlas-converge — compare the code with the spec

Last step of the feature workflow. Includes superpowers verification-before-completion and requesting-code-review: run the checks, then compare the result with what was specified.

Tools may be deferred: load them with ToolSearch (`select:mcp__plan-atlas__get_feature,mcp__plan-atlas__get_requirements,mcp__plan-atlas__get_plan,mcp__plan-atlas__update_plan,mcp__plan-atlas__record_converge,mcp__plan-atlas__write_doc`).

## Preconditions

`mcp__plan-atlas__get_feature` (`feature_id`, `view: "compact"`, once per round: this step walks the whole spec; the plan and its tasks are in this result, so do not call `get_plan` to read them): every task in `plan` must be `done`. If not, go back to `atlas-implement`. The round number is `len(feature.meta.converge) + 1`.

## Steps

1. Run the project's verification (tests, linters, build) and read the actual code changes.
2. Read `feature.derived.coverage` from that result: the state of every FR/SC derived from the evidence of the tasks covering it (`uncovered`, `planned`, `claimed`, `implemented`, `verified`). Every requirement that is not `verified` is a gap to act on: reopen the covering task with `start_task` (a check run while the task is done is not recorded), run its check, and complete the task again with `evidence`; add a task for it (step 4), or tell the user which requirements need confirming by hand on the feature's Coverage tab. Then walk the spec and plan from that same result (re-read single requirements later in the round with `mcp__plan-atlas__get_requirements`, not with another `get_feature`): every user story's acceptance scenarios, each FR and SC, edge cases, clarifications, contracts and data model. For each, decide whether the code fulfills it, with evidence (file, test, command output).
3. Classify each gap:
   - `missing` — specified but not implemented;
   - `partial` — implemented incompletely;
   - `contradicts` — implemented differently from the spec;
   - `unrequested` — implemented but not in the spec (remove it, or with the user's agreement add it to the spec with `update_spec`; the spec is locked once the feature has a plan, so pass a `reason` — the change is logged, and changed or removed requirements lose their confirmation and older evidence).
4. If there are gaps, read the plan's full Markdown with `mcp__plan-atlas__get_plan` (`plan_id`, default view: the compact view leaves out the task sections you must send back), append one task per gap at the end of `## 04. Task Breakdown`, numbering on from the last task, and save the full plan with `mcp__plan-atlas__update_plan`:

```markdown
### TASK-014: Reject reviews longer than 2000 characters
- complexity: 2
- depends_on: []
- status: todo
- converge: 1
- gap: missing
- covers: [FR-006]
<What is wrong, evidence, and the acceptance criteria.>
```

5. Record the round: `mcp__plan-atlas__record_converge` (`feature_id`, `gaps` = number of gaps found, `view: "summary"`). Optionally save the round's evidence with `mcp__plan-atlas__write_doc` (`path: "docs/converge-round-<N>.md"`, `step: "converge"`, `view: "summary"`).

## After a fix plan

When every task of a fix plan is `done`, run this skill for the feature it fixes (the feature id in its `fixes`): the fixed requirements count the fix plan's tasks and evidence, and the feature converges again only when they are `verified`.

## Loop and exit

The feature converges only when `gaps == 0` **and** `unverified == 0` (every requirement `verified`). `record_converge` returns `unverified` and `open_requirements` (each with its `state`, covering `tasks` and a `next` step): read them.

- `gaps > 0` → go back to `atlas-implement` for the new tasks, then run `atlas-converge` again.
- `gaps: 0` but `unverified > 0` → the feature stays at converge (flag `evidence_pending`). Work through `open_requirements`; for those only a person can judge, ask the user to confirm them on the Coverage tab, then call `record_converge` again.
- `gaps: 0` and `unverified: 0` → the feature becomes `converged`. Report the evidence to the user.
