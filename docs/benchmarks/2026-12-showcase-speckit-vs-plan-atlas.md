# Showcase: Spec Kit and Plan Atlas on one feature

Measured 2026-12-09 with `scripts/showcase-bench.py`: Claude Code with Claude Opus 5.5,
2 runs per workflow. Plan Atlas 0.7.0; Spec Kit `specify-cli` 1.4.10.dev0; Claude Code 2.1.340.

Plan Atlas adapts Spec Kit's workflow (specify → clarify → plan → checklist → tasks →
analyze → implement → converge). The difference: with Spec Kit the person types each
command; with Plan Atlas the person sends the request once and the `plan-atlas` skill
picks and runs the steps. This showcase runs both the way a person would use them and
compares the process and the result.

## Setup

**The feature** ([`bench/showcase/request.md`](../../bench/showcase/request.md)): a shopping
cart, discount coupons and checkout for the small `shop` library
([`bench/compare/fixture`](../../bench/compare/fixture)), eight methods in `shop/cart.py`.
The request fixes the API and states most of the behavior, but deliberately leaves
**8 business rules open**, as real requests do: are coupon codes case-insensitive, is
stock checked when adding to the cart, is the expiry time inclusive, does a second
coupon replace the first, how is a percent discount rounded, can a discount exceed
the subtotal, does checkout check the coupon again, when does a use count.

**How each workflow is driven**, in one Claude Code session per run:

| | Spec Kit | Plan Atlas |
|---|---|---|
| the person types | `/speckit-specify <request>`, `/speckit-clarify`, `/speckit-plan`, `/speckit-checklist`, `/speckit-tasks`, `/speckit-analyze`, `/speckit-implement`, `/speckit-converge`; once more `/speckit-implement` + `/speckit-converge` when converge left open tasks | the request, plus "Use Plan Atlas for this feature." |
| installed | `specify init --integration claude` in the repository | `plan-atlas setup`, skills and hooks in the repository, the MCP server |
| constitution | not written | not written |

**The person** is simulated: whenever the agent stops, a small model (Claude Haiku 5.5,
no tools, its tokens not counted) reads the agent's last message and types the reply. It
holds the answers to the 8 open rules ([`bench/showcase/answers.md`](../../bench/showcase/answers.md))
but **answers only what the agent asks**, never volunteering a rule. It approves proposals
and confirmations. To Spec Kit it never says to go on to another step, because the person
types the next command. To Plan Atlas it says "Continue." when the agent stops before the
work is done.

**Scoring** (completeness, out of 100, as in [compare-methods](2026-12-compare-methods.md)):
28 hidden acceptance tests never shown to the agent, 50 points (19 for what the request
states, 9 for the open rules, which a question had to settle); how many of 12 broken
versions of a reference implementation the agent's own tests catch (6 break a stated rule,
6 an open rule), 25; the agent's own suite passing, 10; a written spec, plan and task
list, 15.

## Results

| | Spec Kit | Plan Atlas |
|---|---:|---:|
| messages the person typed | 20 / 23 (10 commands, 10–13 answers) | **3 / 8** (1 request, 2–7 answers) |
| questions the agent asked (stops that waited for the person) | 10 / 13 | 2 / 5 |
| open rules the person was asked about | 7 / 5 of 8 | 6 / 7 of 8 |
| cost | $6.32 / $5.66 | **$1.65 / $2.44** |
| weighted tokens | 1,995,353 / 1,667,330 | **463,906 / 724,422** |
| agent turns | 119 / 124 | 57 / 90 |
| time | 19.1 / 20.8 min | **4.7 / 7.4 min** |
| hidden tests: stated behavior | 19/19, 19/19 | 19/19, 19/19 |
| hidden tests: open rules | 8/9, 8/9 | 7/9, 8/9 |
| broken versions caught by the agent's own tests | 7/12, 8/12 | 5/12, 8/12 |
| own suite passes; spec, plan, tasks written | yes | yes |
| **completeness** | **87.8 / 89.9** | **81.8 / 89.9** |

Run 1 / run 2. Weighted tokens = input + 1.25 × cache write + 0.1 × cache read + 5 × output.

Open rules missed in the hidden tests: Spec Kit run 1 case-insensitive codes; run 2 stock
checked when adding. Plan Atlas run 1 both of these; run 2 case-insensitive codes.

## How each workflow got there

**Spec Kit** ran every command it was given, and converge left open tasks in both runs, so
both ran a second implement and converge. `/speckit-clarify` asked its questions one per
turn (3–5 questions); `/speckit-checklist` asked three questions about the checklist's
scope; `/speckit-analyze` reported inconsistencies between spec, plan and tasks and asked
whether to fix them. Each command is a new message in the same session, which re-reads the
whole conversation each time.

**Plan Atlas** chose its steps from the request. Run 1: specify, plan, a data checklist,
implement, converge. Run 2: specify, plan, tasks, analyze, implement, converge. In both
runs it skipped clarify. Instead, `atlas-specify` wrote the open points into the spec as
**assumptions** and asked the person to confirm them, together with the proposed steps, in
one message. The person corrected them all in one reply. After the feature was done, run 2
proposed a small extra piece of work (a `.gitignore` as a small spec), which the simulated
person accepted. That added a few turns.

## What this shows

- **What the orchestration saves.** For the same result on what the request states (19/19
  hidden tests in every run), Plan Atlas took about **a third of the cost, a third of the
  time and a quarter of the typing**. This comes from three things: one request instead of
  ten commands, one confirmation of all open points instead of one question per turn, and
  optional steps (clarify, checklist, analyze) run only when a signal calls for them.
- **What it costs.** Asking in one batch means the agent asks only about the gaps it
  notices. An open rule nobody wrote down as an assumption goes unasked. Plan Atlas run 1
  missed two rules this way; Spec Kit's clarify also missed one rule per run.
- **Test thoroughness varies.** Plan Atlas run 1's tests caught 5 of 12 broken versions:
  they missed stock not going down, an uncapped discount, and checkout not checking the
  coupon again. That is most of the gap in completeness. Spec Kit caught 7–8.
- **Two runs per workflow.** The 3–6 point difference in completeness is within the
  run-to-run spread. The differences in cost, time and typing (3–4×) held in both runs.

## Reproduce

```sh
scripts/showcase-bench.py --runs 2 --specify /path/to/specify --out target/showcase
```

It needs `claude` and Spec Kit's `specify` on the machine. Each run writes
`target/showcase/<workflow>-<n>.log` (the whole conversation, with the simulated person's
replies), `<workflow>-<n>.json` (the numbers) and `<workflow>-<n>-work/` (the repository and
the Plan Atlas store it produced).

A first batch was discarded: the simulated person told Spec Kit to go on to the next step,
so later commands found nothing left to do, and the cost of resumed sessions was added up
although Claude Code reports it as a running total. Both are fixed in the script.
