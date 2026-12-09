---
name: atlas-checklist
description: Use when a Plan Atlas feature touches security, API, UI/UX, performance or data and needs a requirements-quality checklist for that domain — "unit tests for the requirements writing" (CHK items) saved with write_checklist and ticked by the reviewer in the web app. Optional step of the spec-driven workflow, after plan and before tasks; its checklists gate implement.
---

# atlas-checklist — unit tests for the requirements

Optional step (spec-kit `/checklist`), enabled when the feature touches security, API, UI, performance or data. One checklist per domain (`security`, `api`, `ui`, `performance`, `data`, ...).

A checklist tests the **text of the requirements** — is it complete, clear, consistent, measurable, covering the scenarios? — never whether the code works. A ticked item means a reviewer confirmed the written requirement meets the bar, not that it is implemented.

Tools may be deferred: load them with ToolSearch (`select:mcp__plan-atlas__get_feature,mcp__plan-atlas__write_checklist`).

## Inputs

`mcp__plan-atlas__get_feature` (`feature_id`, `view: "compact"`) → `feature.spec` (stories, FR/SC, sections), `feature.checklists` (existing items), `plan`, and `feature.meta.track.reasons.checklist` (which domains were meant). Ask the user about focus or depth only if the domains are unclear (at most 3 short questions).

## Item format

```markdown
# Security Checklist: <feature title>
## <Category, e.g. Authorization>
- [ ] CHK001 Are the roles allowed to edit a review specified? [Completeness, Spec §FR-004]
- [ ] CHK002 Is "rate limited" quantified with a threshold and window? [Clarity, Spec §FR-007]
- [ ] CHK003 Is the behavior for an expired session defined? [Gap]
```

- Each item is a question about the requirements: `- [ ] CHK### <question> [Dimension, Spec §X]`.
- Dimensions: Completeness, Clarity, Consistency, Measurability, Coverage, Edge Case, Non-Functional, Dependency, Assumption, Ambiguity, Conflict, Gap.
- At least 80% of items carry a reference to a spec section or id (`Spec §FR-001`, `Spec §US2`, `Spec §Edge Cases`), or `[Gap]` for a missing requirement.
- **Forbidden:** items that test the implementation — no "Verify ...", "Test ...", "Confirm ...", "Check that the button works", no code or test steps.
- Group items under `##` categories; keep each checklist focused (roughly 10–40 items).

## Tool call

`mcp__plan-atlas__write_checklist` (`feature_id`, `domain`, `markdown`, `view: "summary"`) for each domain. Items are appended to `checklists/<domain>.md` and renumbered after the existing ones; existing items are never removed or ticked. Generate every item unchecked.

## Exit and next

- Tell the user which checklists were written and that they tick items in the Plan Atlas web app (Checklist tab). Unclear requirements found here should be fixed in the spec (`update_spec`) or raised with the user. Once the feature has a plan, `update_spec` needs a `reason` (the change is logged).
- The step counts as done when every domain checklist is fully ticked; `atlas-implement` warns while any checklist (including `requirements.md`) is not.
- Next: `atlas-tasks`.
