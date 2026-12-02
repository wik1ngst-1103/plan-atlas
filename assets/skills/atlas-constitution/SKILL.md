---
name: atlas-constitution
description: Use when the user wants to set, write, review or amend the project's constitution — its core principles, engineering rules, non-negotiables or governance — in the Plan Atlas spec-driven workflow. Optional, once per project; stored in Plan Atlas with get_constitution / update_constitution, never in the repository.
---

# atlas-constitution — project principles

Optional and outside the feature flow: one `constitution.md` per project, adapted from spec-kit's `/constitution`. Stored only in Plan Atlas — never write it into the repository.

Tools may be deferred: load them with ToolSearch (`select:mcp__plan-atlas__get_constitution,mcp__plan-atlas__update_constitution`).

## Steps

1. Call `mcp__plan-atlas__get_constitution` (`project` defaults to the current repository). `null` means none yet.
2. Gather the principles from the user (and from the codebase: tests, CI, conventions). Ask one question at a time; do not invent rules the user has not agreed to.
3. Write the full document in this shape:

```markdown
# <Project> Constitution

## Core Principles

### I. <Principle name>
<Rule stated with MUST / SHOULD, and why.>

### II. <Principle name>
...

## <Additional constraints, e.g. Technology & Quality Standards>

## Governance
<How the constitution is amended and how compliance is checked.>

**Version**: 1.0.0 | **Ratified**: YYYY-MM-DD | **Last Amended**: YYYY-MM-DD
```

   - Each principle is declarative and testable; no vague "should be good".
   - On amendment bump the version (MAJOR = principle removed or redefined, MINOR = principle added or materially expanded, PATCH = wording) and set **Last Amended** to today; keep **Ratified**.
4. Save with `mcp__plan-atlas__update_constitution` (`project`, `markdown`) — it replaces the whole file.

## Exit and next

- Done when the user approves the text and it is saved.
- A project with a constitution enables `atlas-analyze` for its features (propose it in `set_track`). Continue with `atlas-specify` for a feature, or return to the current step.
