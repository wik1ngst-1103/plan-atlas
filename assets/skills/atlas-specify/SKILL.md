---
name: atlas-specify
description: Use when starting a new feature, writing a spec or feature specification, turning an idea or brainstorm into requirements, or when brainstorming produces a design — the first step of the Plan Atlas spec-driven workflow. Creates the feature with create_feature (spec + requirements checklist) and proposes the track with set_track. Never writes the spec into the repository (not docs/superpowers/specs/).
---

# atlas-specify — write the spec

First step of the feature workflow (spec-kit `/specify`). Use it for work that changes user-visible behavior or has two or more steps, and for small work as a **small spec** (below). A bug against a requirement that already exists is a fix plan instead (see the `plan-atlas` skill). If superpowers brainstorming is active, keep its one-question-at-a-time dialogue, but the resulting spec goes to Plan Atlas, never to `docs/superpowers/specs/` or any repo path.

Tools may be deferred: load them with ToolSearch (`select:mcp__plan-atlas__create_feature,mcp__plan-atlas__set_track,mcp__plan-atlas__get_constitution,mcp__plan-atlas__search_plans`).

## Inputs

- The user's description of the feature (ask for the goal if it is missing).
- `mcp__plan-atlas__get_constitution` — principles to respect; a constitution also enables analyze.
- `mcp__plan-atlas__search_plans` with the topic — related plans and features to avoid duplicates.

## Write the spec

Describe WHAT users need and WHY — never HOW (no languages, frameworks, APIs, file names). Use this structure:

```markdown
# Feature Specification: <title>

## User Scenarios & Testing
### User Story 1 - <short title> (Priority: P1)
<The journey in plain language.> **Why this priority**: ... **Independent Test**: ...
**Acceptance Scenarios**:
1. **Given** ..., **When** ..., **Then** ...
### User Story 2 - ... (Priority: P2)
### Edge Cases
- What happens when ...?

## Requirements
### Functional Requirements
- **FR-001**: System MUST ...
### Key Entities
- **<Entity>**: what it represents, key attributes (no storage details)

## Success Criteria
- **SC-001**: <measurable, technology-agnostic outcome, e.g. "Users finish X in under 1 minute">

## Assumptions
- ...
```

- User stories are prioritized (P1, P2, ...) and each is independently testable.
- Every requirement is testable and unambiguous. Make informed guesses for reasonable defaults and record them under Assumptions.
- Mark only real decisions you cannot guess with `[NEEDS CLARIFICATION: <question>]` — at most 3, the ones with the biggest impact on scope, security or UX.

## Requirements checklist

Also write a spec-quality checklist (always, not an optional step) and pass it as `requirements_checklist`:

```markdown
# Requirements Checklist: <title>
## Content Quality
- [ ] CHK001 Is the spec free of implementation details (languages, frameworks, APIs)? [Clarity]
## Requirement Completeness
- [ ] CHK002 Is every functional requirement testable and unambiguous? [Measurability, Spec §FR-001]
- [ ] CHK003 Are success criteria measurable and technology-agnostic? [Measurability, Spec §SC-001]
- [ ] CHK004 Are edge cases and scope boundaries identified? [Coverage, Spec §Edge Cases]
```

## Tool calls

1. `mcp__plan-atlas__create_feature` with `title`, `short_name` (2–4 words, kebab-case), `spec_markdown`, `requirements_checklist` (and `project` only if not the current repo) and `view: "summary"`. The result's `feature_id` is the feature id (e.g. `FEAT-shop-003`).
2. Choose the optional steps with the signals:
   - `clarify` — the spec still has `[NEEDS CLARIFICATION]` or the scope is vague;
   - `checklist` — it touches security, API, UI, performance or data (one checklist per domain);
   - `analyze` — ≥ 2 user stories, or > ~15 tasks expected, or the project has a constitution.
3. `mcp__plan-atlas__set_track` with `feature_id`, `proposed` (e.g. `["clarify", "checklist"]`), `reasons` with one entry for EACH of `clarify`, `checklist` and `analyze` — why it is enabled or why it is skipped (e.g. `{"clarify": "2 NEEDS CLARIFICATION markers", "checklist": "touches the public API", "analyze": "small feature, no constitution"}`), `confirmed: false` and `view: "summary"`.
4. Show the user the spec summary and the proposed track with reasons; ask them to confirm or change it (in chat, or with one click in the Plan Atlas web app).
5. When they answer in chat, call `set_track` again with the final `proposed`, `reasons`, `confirmed: true` and `view: "summary"`. If they confirmed on the web, `get_feature` shows `track.confirmed: true`.

## Small spec

For small work with no matching requirement — a bug where no requirement exists yet, a config change, a dependency bump, cleanup — write a small spec instead of the full template. It fixes the input of the work in a few lines so the agent neither drifts nor invents:

```markdown
# Spec: <title>
## Problem
Why it is needed, the current state, how to reproduce it if it is a bug.
## Requirements
- **FR-001**: <one testable outcome>
- **FR-002**: <at most a few more>
## Out of scope
- What this work will not touch.
```

- At least one `FR-` requirement is required (`create_feature` refuses otherwise). Keep it to 1–3 requirements; more than 3 requirements or 5 tasks raises `small_spec_grew` — consider a full feature.
- Without `## Out of scope` you get a warning (`small_spec_no_scope`).
- **Show the small spec to the user in chat and get their agreement** before creating it. That is the moment the input is fixed.
- Then `mcp__plan-atlas__create_feature` with `title`, `spec_markdown` and `kind: "small"` and `view: "summary"` (no checklist, no `set_track`). The server writes the spec active and confirmed, skips clarify / checklist / analyze, and creates `plan.md` with one task (`TASK-001`, covering every requirement). The result's `plan_id` is ready: go straight to `start_task`, do the work, `complete_task` with evidence, then `record_converge`. If the work grows, add tasks with `update_plan`.

## Exit and next

- Done when the feature exists and `track.confirmed` is `true`. Do not start planning before that.
- Next: `atlas-clarify` if enabled, otherwise `atlas-plan`.
