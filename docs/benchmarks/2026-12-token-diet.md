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
