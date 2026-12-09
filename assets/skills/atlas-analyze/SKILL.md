---
name: atlas-analyze
description: Use when a Plan Atlas feature has spec, plan and tasks and needs a read-only consistency analysis before implementation — finds duplication, ambiguity, underspecification, constitution conflicts, coverage gaps and inconsistencies across spec, plan and tasks, and saves the findings report as analysis.md with write_doc. Optional step, enabled for 2+ user stories, more than ~15 tasks, or a project constitution.
---

# atlas-analyze — cross-artifact consistency check

Optional step (spec-kit `/analyze`), after `atlas-tasks` and before `atlas-implement`. **Read-only**: do not change the spec, plan or checklists in this step. The only write is the report, `analysis.md`.

Tools may be deferred: load them with ToolSearch (`select:mcp__plan-atlas__get_feature,mcp__plan-atlas__get_constitution,mcp__plan-atlas__write_doc`).

## Inputs

`mcp__plan-atlas__get_feature` (`feature_id`, `view: "compact"`) → spec (stories, FR/SC, sections), checklists, docs, and `plan` with its tasks (`story`, `covers`, `depends_on`, body). Do not call `get_plan` as well: the plan is already in this result. `mcp__plan-atlas__get_constitution`.

## Detection passes

- **Duplication** — near-duplicate requirements or tasks.
- **Ambiguity** — vague adjectives without a measure ("fast", "secure", "intuitive"), leftover `[NEEDS CLARIFICATION]`, TODO placeholders.
- **Underspecification** — requirements without measurable outcome, stories without acceptance scenarios, tasks naming files or components the spec/plan never defines.
- **Constitution alignment** — any conflict with a MUST principle is always **CRITICAL**.
- **Coverage gaps** — FR/SC with no task (`covers`), tasks covering nothing, non-functional requirements with no task.
- **Inconsistency** — terminology drift, entities in the plan missing from the spec (or the reverse), task order contradicting `depends_on`, conflicting requirements.

Severity: **CRITICAL** (constitution conflict, a P1 story or core requirement with zero coverage), **HIGH** (conflicting or untestable requirement, security/performance ambiguity), **MEDIUM** (terminology drift, missing non-functional coverage, underspecified edge case), **LOW** (wording, minor redundancy).

## Report (analysis.md)

```markdown
# Specification Analysis Report: <feature title>

| ID | Category | Severity | Location(s) | Summary | Recommendation |
|----|----------|----------|-------------|---------|----------------|
| A1 | Coverage | CRITICAL | Spec §FR-004 | No task covers FR-004 | Add a task covering FR-004 |

## Coverage Summary
| Requirement | Has Task? | Task IDs | Notes |

## Constitution Alignment Issues
## Unmapped Tasks
## Metrics
- Total requirements / total tasks / coverage % / ambiguity count / duplication count / critical issues

## Next Actions
```

- At most 50 findings in the table; summarize any overflow in one line.
- Stable IDs prefixed by category initial (A1, D1, U1, ...); every finding names its location.
- Report zero issues explicitly if there are none.

## Tool call

`mcp__plan-atlas__write_doc` (`feature_id`, `path: "analysis.md"`, `markdown`, `step: "analyze"`, `view: "summary"`). It overwrites the previous report and records the current task-set hash, so the report is flagged stale when tasks change.

## Exit and next

- Show the user the summary and the CRITICAL/HIGH findings, and offer concrete remediation edits. Apply them only after the user agrees, outside this step (`update_spec` / `update_plan`); `update_spec` needs a `reason` here, since the feature already has a plan. Then run `atlas-analyze` again.
- Recommend resolving CRITICAL findings before implementing.
- Next: `atlas-implement`.
