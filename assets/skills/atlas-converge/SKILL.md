---
name: atlas-converge
description: Use when every task of a Plan Atlas feature is done and you must check the finished work against the spec and plan before calling it complete — verification, final review, "is it done?", gap analysis. Gaps become new converge tasks via update_plan, the round is recorded with record_converge, and implement → converge repeats until a round finds 0 gaps.
---

# atlas-converge — compare the code with the spec

Last step of the feature workflow. Includes superpowers verification-before-completion and requesting-code-review: run the checks, then compare the result with what was specified.

Tools may be deferred: load them with ToolSearch (`select:mcp__plan-atlas__get_feature,mcp__plan-atlas__get_plan,mcp__plan-atlas__update_plan,mcp__plan-atlas__record_converge,mcp__plan-atlas__write_doc`).

## Preconditions

`mcp__plan-atlas__get_feature` (`feature_id`): every task in `plan` must be `done`. If not, go back to `atlas-implement`. The round number is `len(feature.meta.converge) + 1`.

## Steps

1. Run the project's verification (tests, linters, build) and read the actual code changes.
2. Walk the spec and plan: every user story's acceptance scenarios, each FR and SC, edge cases, clarifications, contracts and data model. For each, decide whether the code fulfills it, with evidence (file, test, command output).
3. Classify each gap:
   - `missing` — specified but not implemented;
   - `partial` — implemented incompletely;
   - `contradicts` — implemented differently from the spec;
   - `unrequested` — implemented but not in the spec (remove it, or with the user's agreement add it to the spec with `update_spec`).
4. If there are gaps, append one task per gap at the end of `## 04. Task Breakdown`, numbering on from the last task, and save the full plan with `mcp__plan-atlas__update_plan`:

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

5. Record the round: `mcp__plan-atlas__record_converge` (`feature_id`, `gaps` = number of gaps found). Optionally save the round's evidence with `mcp__plan-atlas__write_doc` (`path: "docs/converge-round-<N>.md"`, `step: "converge"`).

## Loop and exit

- `gaps > 0` → go back to `atlas-implement` for the new tasks, then run `atlas-converge` again.
- `gaps: 0` → only when every task is done; the feature becomes `converged`. Report the evidence to the user.
