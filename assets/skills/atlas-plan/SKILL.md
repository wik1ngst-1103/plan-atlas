---
name: atlas-plan
description: Use when a Plan Atlas feature spec is ready (track confirmed) and you need the technical plan — architecture, technical analysis, research, data model, contracts, quickstart. Also use when superpowers writing-plans fires for a feature. Creates the feature's single plan with create_plan + feature_id and saves design docs with write_doc; never writes plans into the repository (not docs/superpowers/plans/).
---

# atlas-plan — technical plan and design docs

Spec-driven step (spec-kit `/plan`; superpowers writing-plans, first half). Each feature has exactly one plan. The plan goes to Plan Atlas only — never to `docs/superpowers/plans/` or any repo path.

Tools may be deferred: load them with ToolSearch (`select:mcp__plan-atlas__get_feature,mcp__plan-atlas__create_plan,mcp__plan-atlas__write_doc,mcp__plan-atlas__get_taxonomy,mcp__plan-atlas__search_plans,mcp__plan-atlas__get_constitution`).

## Preconditions

`mcp__plan-atlas__get_feature` (`feature_id`) → `feature.meta.track.confirmed` must be `true`. If it is not, ask the user to confirm the track (see `atlas-specify`) and stop. If clarify is enabled and `feature.spec.needs_clarification > 0`, warn the user and suggest `atlas-clarify` first.

## Steps

1. Read the spec (`feature.spec`), the codebase, and the constitution (`mcp__plan-atlas__get_constitution`). Note every constitution principle the design must satisfy; justify any violation in section 03.
2. Research unknowns (libraries, patterns, integrations). For each decision record: Decision, Rationale, Alternatives considered. Save with `mcp__plan-atlas__write_doc` (`feature_id`, `path: "research.md"`, `markdown`, `step: "plan"`, `view: "summary"`).
3. As needed, save more design docs with `write_doc`, `step: "plan"` and `view: "summary"`:
   - `data-model.md` — entities, fields, relations, validation rules, state transitions (from Key Entities);
   - `contracts/<name>.md` — one per interface (API endpoint, CLI command, event, MCP tool), `<name>` matching `[a-z0-9][a-z0-9-]*`;
   - `quickstart.md` — how to run and check the feature end to end.
4. Call `mcp__plan-atlas__get_taxonomy` and `mcp__plan-atlas__search_plans` (topic and likely tags) for `tags` and `related`.
5. Create the plan with `mcp__plan-atlas__create_plan` (`markdown`, `feature_id`). Use the Plan Atlas structure from the `plan-atlas` skill:
   - frontmatter `title`, `tags`, `related` (server assigns `id`, `project`, `created`, `feature`);
   - `## 01. Overview` — what and why, linking to the spec's stories (US1, US2, ...);
   - `## 02. Requirements & Scope` — the FR/SC ids in scope, out of scope;
   - `## 03. Technical Analysis` with `### Current Architecture`, `### Existing Problems`, `### Proposed Architecture` (summarize the design docs; name them);
   - `## 04. Task Breakdown` — leave empty for now; `atlas-tasks` fills it;
   - `## 05. Risks & Rollback`.
   It fails if the feature already has a plan: then revise it with `update_plan` (plan id from `get_feature` → `plan`).
6. Fix any returned `warnings` with `mcp__plan-atlas__update_plan`.

## Exit and next

- Done when the feature's `plan.md` exists with sections 01–03.
- Next: `atlas-checklist` if enabled, otherwise `atlas-tasks`.
