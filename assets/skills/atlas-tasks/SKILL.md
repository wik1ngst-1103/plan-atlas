---
name: atlas-tasks
description: Use when a Plan Atlas feature has its technical plan and needs the task breakdown — dependency-ordered tasks grouped by user story, each with complexity, story and covers (FR/SC ids), written into section 04 of the feature's plan with update_plan. Also use for the task half of superpowers writing-plans. Re-checks the "> 15 tasks" signal and re-proposes analyze.
---

# atlas-tasks — break the plan into tasks

Spec-driven step (spec-kit `/tasks`; superpowers writing-plans, second half). Tasks live inside the feature's `plan.md`, section `## 04. Task Breakdown` — there is no separate tasks file and nothing is written to the repository.

Tools may be deferred: load them with ToolSearch (`select:mcp__plan-atlas__get_feature,mcp__plan-atlas__get_doc,mcp__plan-atlas__get_plan,mcp__plan-atlas__update_plan,mcp__plan-atlas__set_track`).

## Inputs

`mcp__plan-atlas__get_feature` (`feature_id`, `view: "summary"`) → `feature.spec` (stories with priority, FR/SC ids and text), `feature.docs` (paths only), and `plan` (its id and task list). Read the design docs you need (`data-model.md`, `contracts/*.md`, `research.md`) with `mcp__plan-atlas__get_doc` (`feature_id`, `path`) and the full plan with `get_plan` (default full view: you rewrite the whole plan with `update_plan`).

## Write the tasks

Order: setup → foundational (blocks every story) → one group per user story in priority order (P1 first, each independently testable) → polish/cross-cutting. Each task:

```markdown
### TASK-003: Review submission endpoint
- complexity: 3
- depends_on: [TASK-001, TASK-002]
- status: todo
- tags: [domain/backend]
- story: US1
- covers: [FR-001, FR-003, SC-001]
<What to change (exact files or modules), how to test it, acceptance criteria.>
```

- `complexity` 1–5 (model/effort default from it; see the `plan-atlas` skill table); add `model`/`effort` only to override.
- `story` = the user story it serves (`US1`, `US2`, ...); omit for setup/foundational/polish tasks.
- `covers` = the FR/SC ids it implements. Every FR and SC in scope must be covered by at least one task.
- Tests come with the work they verify (write the failing test first when the project uses TDD).
- `depends_on` gives a valid order; tasks without dependencies between them can run in parallel.
- Tags come from the taxonomy only.

## Tool calls

1. Rebuild the full plan Markdown (frontmatter and sections 01–05 unchanged), put the tasks under `## 04. Task Breakdown`, and save with `mcp__plan-atlas__update_plan` (`plan_id`, `markdown`). Fix any `warnings` with another `update_plan`.
2. Re-check the analyze signal: if there are more than 15 tasks and `analyze` is not in `feature.meta.track.proposed`, call `mcp__plan-atlas__set_track` with `proposed` = the current steps plus `"analyze"`, `reasons` = the existing `feature.meta.track.reasons` with `analyze` set to `"<N> tasks"` (`set_track` replaces the whole map, so keep the clarify and checklist reasons), `confirmed: false` and `view: "summary"`. Ask the user; on a yes call `set_track` again with `confirmed: true`. Do not continue until the track is confirmed again.

## Exit and next

- Done when section 04 has at least one task and every FR/SC is covered (list any uncovered id to the user).
- Next: `atlas-analyze` if enabled, otherwise `atlas-implement`.
