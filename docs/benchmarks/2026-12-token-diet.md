# Token diet: measured before and after

Change: `get_feature` `view: "summary"`, new `get_requirements` and `get_doc`, and the
`atlas-implement` / `atlas-tasks` / `atlas-converge` skills using them
(plan: `docs/superpowers/plans/2026-12-04-token-diet-get-feature.md`).
Base: `origin/main` at `2fbb1f2`. Measured 2026-12-04.

## A. Replayed tool calls (deterministic, offline)

`scripts/token-bench.sh --tasks <N>` replays the tool calls each skill tells the agent to
make on a fixed feature (3 stories, 12 FR + 4 SC, 5 design docs of 3 KB, a 25-item
checklist, N tasks) and measures the text of every tool result. Tokens are estimated as
bytes / 4. No credentials were available here for exact `count_tokens` numbers
(`--exact` adds them).

| step | 5 tasks: before → after | 20 tasks: before → after | 40 tasks: before → after |
|---|---|---|---|
| tasks | 14,676 → 6,893 (−53%) | 26,031 → 13,692 (−47%) | 41,181 → 22,767 (−45%) |
| checklist | 11,934 → 11,934 (0%) | 17,652 → 17,652 (0%) | 25,282 → 25,282 (0%) |
| analyze | 14,677 → 14,677 (0%) | 26,032 → 26,032 (0%) | 41,182 → 41,182 (0%) |
| implement | 99,821 → 31,140 (−69%) | 716,020 → 343,723 (−52%) | 2,347,420 → 1,287,584 (−45%) |
| converge | 25,162 → 25,162 (0%) | 38,133 → 38,133 (0%) | 55,363 → 55,363 (0%) |
| **total** | **166,270 → 89,806 (−46%)** | **823,868 → 439,232 (−47%)** | **2,510,428 → 1,432,178 (−43%)** |

Inside implement (20 tasks), by tool:

| tool | calls | before | after |
|---|---:|---:|---:|
| `get_feature` | 21 → 1 | 379,600 | 3,743 (summary, gate check) |
| `get_requirements` | 0 → 20 | – | 3,560 |
| `start_task` | 20 | 167,660 | 167,660 |
| `complete_task` | 20 | 168,760 | 168,760 |

**compat:** the old call sequence on the new binary returns the same bytes as the old
binary at all three sizes (0 payloads differ): clients that do not pass `view` see no
change.

Against the plan's targets: total ≥ 40% **met** (43–47%); implement ≥ 70% **not met**
(45–69%); compat = 0 **met**. The per-task spec reads this change targets dropped by 98%;
what is left of implement is `start_task` and `complete_task`, which each return the whole
plan (≈ 33 KB here) and are outside this change.

## B. Real Claude Code runs (small, cheap)

`scripts/e2e-bench.sh --runs 3`: `claude -p` with `haiku`, a seeded feature of 3 tasks
(each appends one line to a file; no checklist step), the plan-atlas binary and the
`atlas-*` skills of the same revision, nothing installed into `~/.claude`. All 6 runs
finished all 3 tasks. Total spend ≈ $0.16.

| variant | cost USD (median, min–max) | cache write tokens (median) | plan-atlas tool-result bytes (median) |
|---|---|---:|---:|
| before | 0.0151 (0.0143–0.0172) | 45,680 | 90,575 |
| after | 0.0143 (0.0138–0.0159) | 40,881 | 68,608 |
| Δ | −5.5% | −10.5% | −24% |

What the runs show that A cannot:

- With the old skill the model did **not** re-read `get_feature` before each task, as the
  skill asks; it read it once. Real savings are therefore smaller than A's implement
  figure, which assumes the skill is followed.
- With the new skill the model read the summary (9.6 KB instead of 41.6 KB), fetched the
  task bodies once with `get_plan` (8 KB), and in 2 of 3 runs called `get_requirements`
  per task (0.7 KB each).
- `start_task` + `complete_task` (49 KB for 3 tasks) are now 71% of the plan-atlas bytes.
- Dollar cost moves less than bytes: Claude Code's own system prompt and tool definitions
  are read from cache on every turn and dominate a run this small.

## Round 2: compact `start_task` / `complete_task`

Both take `view: "summary"` (default `full`, unchanged): `start_task` returns the started
task with its description and the plan's progress, `complete_task` the task's status,
`level`, `hints` and progress. `atlas-implement` and the `plan-atlas` skill ask for it.

### A. Replayed tool calls (est. tokens; compat 0 payloads differ at every size)

| step | 5 tasks | 20 tasks | 40 tasks |
|---|---|---|---|
| tasks | 14,676 → 6,893 (−53%) | 26,031 → 13,692 (−47%) | 41,181 → 22,767 (−45%) |
| implement | 99,821 → 4,870 (−95%) | 716,020 → 13,193 (−98%) | 2,347,420 → 24,934 (−99%) |
| **total** | **166,270 → 63,536 (−62%)** | **823,868 → 108,702 (−87%)** | **2,510,428 → 169,528 (−93%)** |

checklist, analyze and converge are unchanged (they need the full feature). The implement
target (≥ 70%) is now **met** at every size.

### B. Real Claude Code runs (haiku, 3 tasks, 3 runs each, all 9/9 tasks done per variant)

| variant | cost USD (median, min–max) | cache write tokens (median) | plan-atlas tool-result bytes (median) |
|---|---|---:|---:|
| before | 0.0164 (0.0146–0.0181) | 45,910 | 90,575 |
| after | 0.0120 (0.0119–0.0127) | 26,773 | 26,633 |
| Δ | −27% | −42% | −71% |

`start_task` + `complete_task` fell from 49 KB to 3.9 KB for 3 tasks. The model still
fetched `get_plan` once (8 KB) and now reads `analysis.md` with `get_doc` (3 KB) for the
analyze gate, which the old skill could not see in the summary at all.

Round-2 spend ≈ $0.09; both rounds ≈ $0.25.

## Next lever

The analyze, checklist and converge steps still read the full feature (checklist and
analyze need every requirement's text; converge walks the whole spec). The remaining
fixed cost in a small real run is Claude Code's own context, not Plan Atlas.

## Round 3: compact plan for read-only steps, summary converge

`get_plan` and `get_feature` take `view: "compact"` (the `### TASK-NNN` sections under
`04. Task Breakdown` lose their bodies, which `tasks[].body_md` already carries) and
`record_converge` takes `view: "summary"`. `atlas-analyze` and `atlas-converge` read the
compact feature once instead of the full feature plus `get_plan` again; `atlas-checklist`
reads the compact feature; `atlas-converge` reads the full plan only when it appends gap
tasks with `update_plan` (rewriting a plan from parsed task metadata could lose lines).
Defaults are unchanged. Measured 2026-12-09 against `main` at `91eb679`.

### A. Replayed tool calls (est. tokens; `--before round2`, compat 0 payloads differ at every size)

`scripts/token-bench.sh --base main --before round2 --tasks N`: before = the skills after
rounds 1 and 2, after = round 3.

| step | 5 tasks | 20 tasks | 40 tasks |
|---|---|---|---|
| tasks | 6,893 → 6,893 (0%) | 13,692 → 13,692 (0%) | 22,767 → 22,767 (0%) |
| checklist | 11,934 → 11,143 (−6.6%) | 17,652 → 14,487 (−17.9%) | 25,282 → 18,952 (−25.0%) |
| analyze | 14,677 → 11,144 (−24.1%) | 26,032 → 14,488 (−44.3%) | 41,182 → 18,953 (−54.0%) |
| implement | 4,870 → 4,870 (0%) | 13,193 → 13,193 (0%) | 24,934 → 24,934 (0%) |
| converge | 25,162 → 12,212 (−51.5%) | 38,133 → 16,394 (−57.0%) | 55,363 → 21,899 (−60.4%) |
| **total** | **63,536 → 46,262 (−27.2%)** | **108,702 → 72,254 (−33.5%)** | **169,528 → 107,505 (−36.6%)** |

Against the original baseline (before round 1), 20 tasks: 823,868 → 72,254 est. tokens (−91%).

### B. Real runs on three models (analyze → implement → one converge round)

`scripts/e2e-bench.sh --flow full --runs 3`: a seeded feature of 3 tasks, the binary and
skills of `main` (before) and of this branch (after). Every one of the 18 runs finished all
3 tasks, rewrote `analysis.md` and recorded one converge round. Medians of 3 runs.

| model (harness) | plan-atlas result bytes | weighted tokens¹ | cost USD |
|---|---|---|---|
| Claude Opus 5.5 (Claude Code) | 140,858 → 93,765 (−33%) | 288,166 → 265,913 (−8%) | 1.155 → 1.012 (−12%) |
| DeepSeek V4.1 Flash (`deepseek-flash`, Claude Code via DeepSeek's Anthropic API) | 180,759 → 132,900 (−26%) | 262,028 → 232,906 (−11%) | n/a² |
| OpenAI gpt-5 (`scripts/agent-bench.py`) | 139,294 → 133,076 (−4%) | 134,609 → 140,404 (+4%) | n/a² |

¹ input + 1.25 × cache write + 0.1 × cache read + 5 × output (the ratios of Anthropic's list
prices). ² No price table is applied to non-Anthropic models; Claude Code's own figure for
them is not a real price.

What the runs show:

- Opus and DeepSeek follow the skills closely, and the savings land where A predicts:
  `record_converge` fell from about 40 KB to 2.3–2.9 KB and the second `get_plan` is gone.
- gpt-5 with the old skills skipped the full `get_feature` in converge that the skill asks
  for; with the new skills it reads the compact feature as asked, which uses up most of the
  `record_converge` saving. Its weighted tokens move within run-to-run noise (OpenAI's prompt
  cache hit rate varies between runs).
- The biggest result left is now a **write**: `write_doc` returns the whole feature
  (34–40 KB per call), as do `set_track`, `update_spec` and `create_feature`. A summary result
  for the write tools is the next lever.

## Round 4: summary results of the write tools

`create_feature`, `update_spec`, `set_track`, `write_doc` and `write_checklist` take
`view: "summary"` (ids, status, step, track, plan id, requirement ids, warnings, last spec
change, checklist counts, document paths) instead of echoing the whole feature back; every
skill passes it. Default unchanged.

### A. Replayed tool calls (same binary; `round3` scenario vs round 4)

A `writes` step replays `set_track` twice and `write_doc` twice on the seeded feature.

| step | 5 tasks | 20 tasks | 40 tasks |
|---|---|---|---|
| writes (4 calls) | 34,468 → 772 (−97.8%) | 34,792 → 772 (−97.8%) | 35,232 → 772 (−97.8%) |
| other steps | unchanged | unchanged | unchanged |
| **total** | **76,194 → 42,498 (−44.2%)** | **102,509 → 68,489 (−33.2%)** | **138,200 → 103,740 (−24.9%)** |

### B. Real runs: the whole workflow from a request (`scripts/compare-bench.sh --methods plan-atlas`)

Same input as the method comparison (`bench/compare/`): specify → plan → tasks → implement →
converge from a feature request, scored with the hidden acceptance tests. Medians.

| model | runs (round 3 / round 4) | write-tool result bytes | all Plan Atlas result bytes | weighted tokens | turns | cost USD |
|---|---|---:|---:|---:|---:|---:|
| Claude Opus 5.5 | 2 / 6 | 51,658 → 2,926 (−94%) | 59,262 → 19,436 (−67%) | 349,584 → 278,141 (−20%) | 47.5 → 46 | 1.254 → 0.994 (−21%) |
| DeepSeek V4.1 Flash | 5 / 3 | 78,646 → 3,344 (−96%) | 146,172 → 56,154 (−62%) | 525,269 → 312,833 (−40%) | 71 → 55 | n/a |

Every run passed all 21 hidden acceptance tests; completeness stayed 100 except one DeepSeek
round-4 run at 97.5 (its own tests missed one of the 10 mutants).

How the baselines were taken, and one surprise:

- The A/B was run on one binary with two skill sets (round-3 skills rebuilt by undoing the
  round-4 edits, `--skills`). With the round-3 skills **Opus passed `view: "summary"` on every
  write call anyway**: the tool descriptions (part of the binary) now recommend it. Those 3
  runs are therefore round-4 runs and are pooled with the other 3; the Opus round-3 baseline
  is the 2 Plan Atlas runs of the method comparison (same script and input, same day, binary
  without the new descriptions).
- DeepSeek, given the round-3 skills, mostly kept the full view (12 of 16 write calls), so its
  round-3 baseline pools those 3 runs with the 2 of the method comparison; it understates the
  saving slightly.
- DeepSeek's median turns fell 71 → 55, but turn counts vary widely between runs (54–78), so
  part of its −40% may be run-to-run spread rather than the change.
