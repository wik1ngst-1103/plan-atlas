---
name: atlas-clarify
description: Use when a Plan Atlas feature spec has [NEEDS CLARIFICATION] markers, vague scope or open questions to resolve before planning — asks the user up to 5 targeted questions one at a time, records the answers under Clarifications and applies them to the spec with update_spec. Optional step of the spec-driven workflow, between specify and plan.
---

# atlas-clarify — resolve ambiguity in the spec

Optional step (spec-kit `/clarify`), enabled when the spec still has `[NEEDS CLARIFICATION]` or the scope is vague. Run it before `atlas-plan`.

Tools may be deferred: load them with ToolSearch (`select:mcp__plan-atlas__get_feature,mcp__plan-atlas__update_spec`).

## Inputs

`mcp__plan-atlas__get_feature` (`feature_id`) → `feature.spec`: its `sections` (with `body_md`), `needs_clarification` count, stories and requirements.

## Steps

1. Scan the spec for ambiguity: functional scope and out-of-scope, data and entities, user flows and error/empty states, non-functional targets (performance, security, accessibility), integrations, edge cases, constraints and trade-offs, terminology, completion signals. Include every `[NEEDS CLARIFICATION]` marker.
2. Rank candidate questions by impact on architecture, tests, UX or compliance. Keep only questions whose answer changes the work.
3. Ask **at most 5 questions in total, one at a time**. Each question is either:
   - multiple choice with 2–5 options in a small table (`Option | Description`), with your recommended option first and why; or
   - a short answer (≤ 5 words) with your suggested answer.
   The user may accept the recommendation ("yes"), pick an option, or answer freely.
4. After each accepted answer:
   - add `- Q: <question> → A: <answer>` under `## Clarifications` / `### Session YYYY-MM-DD` (today's date; create the headings if missing, reuse today's session if it exists);
   - apply the answer to the right section (requirement, story, edge case, entity, success criterion) and remove the marker it resolves; replace contradicted text instead of adding a duplicate;
   - save the full spec Markdown with `mcp__plan-atlas__update_spec` (`feature_id`, `spec_markdown`, `view: "summary"`) — save after every answer so nothing is lost.
5. Stop when every critical ambiguity is resolved, the user says done, or 5 questions were asked.

## Output

Report the number of questions asked, the sections touched, and a coverage summary (Resolved / Deferred / Clear / Outstanding per category). Deferred items stay as `[NEEDS CLARIFICATION]` only if the user explicitly defers them.

## Exit and next

- Done when the spec has `## Clarifications` and no `[NEEDS CLARIFICATION]` left (the Flow map then shows clarify as done).
- Next: `atlas-plan` — only once `track.confirmed` is `true`.
