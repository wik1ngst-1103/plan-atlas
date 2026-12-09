# Four ways to build the same feature: plain, Spec Kit, superpowers, Plan Atlas

Measured 2026-12-09 with `scripts/compare-bench.sh`, 2 runs per method and model.
Plan Atlas is this branch (token diet round 3); Spec Kit is `specify-cli` 1.4.10.dev0;
superpowers is plugin 7.0.2; Claude Code 2.1.340.

## Same input for every run

- **Repository:** a copy of `bench/compare/fixture/`, a tiny Python shop library (users,
  products, 3 tests, standard library only).
- **Request:** `bench/compare/request.md`, the same text in every run: add product reviews
  (`ReviewService` with `add_review`, `list_reviews`, `average_rating`, `delete_review`), with
  exact rules for ids, validation, duplicates, ordering, paging, rounding and permissions.
- **Prompt:** the request, then one sentence naming the method (nothing for plain), then the
  same autonomy sentence for all: work to the end, pick the recommended option instead of
  asking, skip optional steps.
- **Install:** each method is installed into the temporary repository only (project scope):
  nothing for plain; `specify init --here --integration claude` for Spec Kit; the plugin
  directory with `--plugin-dir` for superpowers; `plan-atlas setup` into a scratch config with
  its skills and hooks copied to the repository's `.claude/` and the MCP server passed with
  `--mcp-config` for Plan Atlas. `--setting-sources project` keeps the user's own plugins and
  skills out (checked: a plain run sees only Claude Code's built-in skills).
- **Models:** Claude Opus 5.5, and DeepSeek V4.1 Flash (`deepseek-flash`) through DeepSeek's
  Anthropic-compatible API, both inside Claude Code so Spec Kit's skills and superpowers'
  hooks run as they do for a user.

Every run used the skills it was told to: Spec Kit `speckit-specify → plan → tasks →
implement`; superpowers `brainstorming → writing-plans → executing-plans` (DeepSeek also
`test-driven-development` and `finishing-a-development-branch`); Plan Atlas `atlas-specify →
plan → tasks → implement → converge`.

## How the work is scored

**Completeness, 0–100** (`bench/compare/score.py`, run before anything is added to the
repository):

| part | points | how |
|---|---:|---|
| acceptance | 50 | 21 hidden acceptance tests (`bench/compare/hidden/`), copied in only after the run; one test per sentence of the request |
| test thoroughness | 25 | mutation score of the agent's **own** tests: 10 mutants of a reference implementation, each breaking one sentence of the request (ids from 0, unknown user accepted, rating 6 accepted, 2000 characters refused, duplicates accepted, oldest first, 10 per page, no rounding, anyone deletes, admin refused). A mutant is killed when a test that passes on the reference fails on it |
| own suite | 10 | `python3 -m unittest` passes on the agent's code |
| traceability | 15 | 5 each for a written spec, plan and task list, in the repository or in Plan Atlas |

**Efficiency:** completeness points per million weighted tokens, where weighted tokens =
input + 1.25 × cache write + 0.1 × cache read + 5 × output (the ratios of Anthropic's list
prices, so the kinds of tokens add up in proportion to cost). **Overall** = 0.6 ×
completeness + 0.4 × efficiency relative to the most efficient method of the same model.

## Results: Claude Opus 5.5

| rank | method | completeness | cost USD | weighted tokens | minutes | points per $ | overall |
|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | plain | 85.0 | 0.25 | 57,175 | 0.8 | 342.0 | 91.0 |
| 2 | Spec Kit | 100.0 | 0.86 | 212,420 | 2.2 | 116.6 | 72.7 |
| 3 | superpowers | 96.2 | 0.93 | 233,749 | 2.4 | 103.3 | 68.8 |
| 4 | Plan Atlas | 100.0 | 1.25 | 349,584 | 2.4 | 79.8 | 67.7 |

| method | run | cost USD | input | cache write | cache read | output | turns | min | hidden tests | mutants killed | own suite | spec/plan/tasks | completeness |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|---:|
| plain | 1 | 0.23 | 8 | 13,415 | 83,089 | 5,276 | 5 | 0.7 | 21/21 | 10/10 | pass | – | 85.0 |
| plain | 2 | 0.27 | 12 | 14,610 | 138,649 | 6,149 | 8 | 0.8 | 21/21 | 10/10 | pass | – | 85.0 |
| Spec Kit | 1 | 0.84 | 36 | 48,175 | 750,348 | 15,288 | 23 | 2.2 | 21/21 | 10/10 | pass | SPT | 100.0 |
| Spec Kit | 2 | 0.87 | 32 | 51,696 | 666,834 | 16,355 | 31 | 2.3 | 21/21 | 10/10 | pass | SPT | 100.0 |
| superpowers | 1 | 0.90 | 40 | 61,654 | 738,471 | 15,650 | 23 | 2.3 | 21/21 | 8/10 | pass | SPT | 95.0 |
| superpowers | 2 | 0.96 | 36 | 68,869 | 665,903 | 17,116 | 26 | 2.5 | 21/21 | 9/10 | pass | SPT | 97.5 |
| Plan Atlas | 1 | 1.23 | 54 | 72,719 | 1,547,051 | 17,002 | 47 | 2.4 | 21/21 | 10/10 | pass | SPT | 100.0 |
| Plan Atlas | 2 | 1.28 | 64 | 68,788 | 2,020,319 | 16,084 | 48 | 2.4 | 21/21 | 10/10 | pass | SPT | 100.0 |

## Results: DeepSeek V4.1 Flash

| rank | method | completeness | weighted tokens | minutes | points per 1M weighted tokens | overall |
|---:|---|---:|---:|---:|---:|---:|
| 1 | plain | 83.8 | 66,933 | 0.5 | 1,251.3 | 90.2 |
| 2 | Spec Kit | 100.0 | 257,738 | 1.6 | 388.0 | 72.4 |
| 3 | superpowers | 98.8 | 437,202 | 2.6 | 225.9 | 66.5 |
| 4 | Plan Atlas | 100.0 | 505,189 | 2.1 | 197.9 | 66.3 |

| method | run | input | cache read | output | turns | min | hidden tests | mutants killed | own suite | spec/plan/tasks | completeness |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|---:|
| plain | 1 | 18,278 | 121,472 | 6,258 | 11 | 0.5 | 21/21 | 9/10 | pass | – | 82.5 |
| plain | 2 | 19,775 | 199,808 | 6,479 | 14 | 0.5 | 21/21 | 10/10 | pass | – | 85.0 |
| Spec Kit | 1 | 40,469 | 1,124,736 | 19,862 | 43 | 1.6 | 21/21 | 10/10 | pass | SPT | 100.0 |
| Spec Kit | 2 | 48,506 | 1,184,128 | 19,261 | 47 | 1.5 | 21/21 | 10/10 | pass | SPT | 100.0 |
| superpowers | 1 | 67,600 | 1,865,344 | 26,192 | 52 | 2.4 | 21/21 | 9/10 | pass | SPT | 97.5 |
| superpowers | 2 | 89,976 | 2,323,584 | 33,395 | 57 | 2.9 | 21/21 | 10/10 | pass | SPT | 100.0 |
| Plan Atlas | 1 | 77,318 | 2,681,088 | 24,274 | 70 | 2.1 | 21/21 | 10/10 | pass | SPT | 100.0 |
| Plan Atlas | 2 | 86,091 | 3,446,400 | 22,570 | 71 | 2.1 | 21/21 | 10/10 | pass | SPT | 100.0 |

DeepSeek reports no cache writes; no price is applied to it.

## What the numbers say

- **Every method delivered working code.** All 16 runs passed all 21 hidden acceptance
  tests. On a small, precisely written request the model alone gets the behavior right.
- **The workflows buy documentation and test discipline, at 3.7–7.5× the weighted tokens of a plain
  run.** Spec Kit and Plan Atlas scored 100 in all four runs: a spec, plan and task list, and
  tests that caught every mutant. superpowers missed 1–2 mutants in three of four runs. Plain
  runs wrote good tests (9–10 mutants) but no written trail.
- **Plan Atlas is the most expensive of the four** here: 1.45× Spec Kit's cost on Opus and
  about 2× its weighted tokens on DeepSeek. Its runs take 47–71 turns against 23–47 for
  Spec Kit; each turn re-reads the conversation from cache, so the number of turns, not the
  size of any one tool result, drives the bill. Within Plan Atlas the largest results are
  the write tools (`write_doc`, `set_track`, `update_spec`, `create_feature`), which return
  the whole feature: the next token diet round.
- **What this benchmark does not score:** Plan Atlas's evidence and coverage tracking (which
  requirement is verified by which check), resuming work across sessions, the web app, or a
  large or ambiguous request where a spec and a plan pay for themselves. A one-file feature
  is the case that favors a plain run most.

## Reproduce

```bash
uv tool install specify-cli --from git+https://github.com/github/spec-kit.git
scripts/compare-bench.sh --model claude-opus-5-5 --runs 2 \
  --superpowers <superpowers plugin dir> --specify "$(command -v specify)" --out target/compare-opus
DEEPSEEK_API_KEY=... scripts/compare-bench.sh --provider deepseek --model deepseek-flash --runs 2 \
  --superpowers <superpowers plugin dir> --specify "$(command -v specify)" --out target/compare-deepseek
```

Each run keeps the repository and Plan Atlas home it produced in `<out>/<method>-<run>-work/`
and its transcript in `<out>/<method>-<run>.jsonl`; `bench/compare/report.py` rebuilds the
report and `bench/compare/score.py` rescores a kept repository.

## Update: Plan Atlas after token diet round 4

The tables above are Plan Atlas with round 3. Round 4 (summary results of the write tools,
see `2026-12-token-diet.md`) was measured on the same input with the same script, 6 runs on
Opus and 3 on DeepSeek, all passing 21/21 hidden tests. Ranked again with the other methods'
runs above (overall = 0.6 × completeness + 0.4 × efficiency relative to plain):

| model | method | completeness | cost USD | weighted tokens | points per $ | overall | rank |
|---|---|---:|---:|---:|---:|---:|---:|
| Opus 5.5 | Spec Kit | 100.0 | 0.86 | 212,420 | 116.6 | 72.7 | 2 |
| Opus 5.5 | **Plan Atlas, round 4** | 100.0 | 0.99 | 278,141 | 100.6 | 69.7 | **3** (was 4) |
| Opus 5.5 | superpowers | 96.2 | 0.93 | 233,749 | 103.3 | 68.8 | 4 |
| DeepSeek V4.1 Flash | Spec Kit | 100.0 | – | 257,738 | – | 72.4 | 2 |
| DeepSeek V4.1 Flash | **Plan Atlas, round 4** | 100.0 | – | 312,833 | – | 70.2 | **3** (was 4) |
| DeepSeek V4.1 Flash | superpowers | 98.8 | – | 437,202 | – | 66.5 | 4 |

Plain stays first on both (91.0 / 90.2). The round-4 runs were a separate batch on the same
day; run-to-run spread on Opus was $0.92–1.11.
