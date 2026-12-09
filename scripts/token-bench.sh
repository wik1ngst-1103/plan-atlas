#!/usr/bin/env bash
# Before/after token measurement of the MCP tool results the workflow skills
# read. Builds plan-atlas at <base> (in a temporary git worktree) and at the
# working tree, then runs examples/token_bench.rs three ways:
#   before = baseline scenario on the base binary   (skills as they were)
#   after  = optimized scenario on the current binary (skills as they are)
#   compat = baseline scenario on the current binary (must equal before)
# --before <scenario> replays another scenario as before/compat, e.g. round2
# (the skills after the first two diet rounds) to measure only round 3.
# Usage: scripts/token-bench.sh [--base origin/main] [--before baseline] [--tasks 20]
#                               [--doc-bytes 3000] [--exact] [--out target/token-bench]
# Exits 1 when a run failed or compat differs from before.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BASE=origin/main BEFORE=baseline TASKS=20 DOC=3000 EXACT=0 OUT="$ROOT/target/token-bench"
while [ $# -gt 0 ]; do
  case "$1" in
    --base) BASE="$2"; shift 2 ;;
    --before) BEFORE="$2"; shift 2 ;;
    --tasks) TASKS="$2"; shift 2 ;;
    --doc-bytes) DOC="$2"; shift 2 ;;
    --exact) EXACT=1; shift ;;
    --out) OUT="$2"; shift 2 ;;
    *) echo "unknown argument $1" >&2; exit 2 ;;
  esac
done
cd "$ROOT"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"

WT_PARENT="$(mktemp -d)"; WT="$WT_PARENT/base"
cleanup() { git worktree remove --force "$WT" >/dev/null 2>&1 || true; rm -rf "$WT_PARENT"; }
trap cleanup EXIT
git worktree add --detach "$WT" "$BASE" >/dev/null
echo "building base ($BASE) ..." >&2
(cd "$WT" && CARGO_TARGET_DIR="$ROOT/target/token-bench-base" cargo build -q --bin plan-atlas)
echo "building current ..." >&2
cargo build -q --bin plan-atlas --example token_bench
BASE_BIN="$ROOT/target/token-bench-base/debug/plan-atlas"
CUR_BIN="$ROOT/target/debug/plan-atlas"
BENCH="$ROOT/target/debug/examples/token_bench"

run() { # run <name> <bin> <scenario>
  if "$BENCH" --bin "$2" --scenario "$3" --tasks "$TASKS" --doc-bytes "$DOC" --out "$OUT/$1" >/dev/null 2>"$OUT/$1.err"; then
    echo ok
  else
    echo "$1: $3 scenario failed: $(grep -m1 failed "$OUT/$1.err" || tail -1 "$OUT/$1.err")" >&2
    echo failed
  fi
}
S_BEFORE=$(run before "$BASE_BIN" "$BEFORE")
S_AFTER=$(run after "$CUR_BIN" optimized)
S_COMPAT=$(run compat "$CUR_BIN" "$BEFORE")

if [ "$EXACT" = 1 ]; then
  for r in before after compat; do
    [ -f "$OUT/$r/calls.jsonl" ] && "$ROOT/scripts/count-tokens.sh" "$OUT/$r" >&2 || true
  done
fi

# Per-step totals of one run as JSON: {step: {calls, bytes, est, exact}}.
totals() {
  local d="$OUT/$1" exact='{}'
  [ -f "$d/calls.jsonl" ] || { echo '{}'; return; }
  if [ -f "$d/tokens.tsv" ]; then
    exact=$(tail -n +2 "$d/tokens.tsv" | jq -Rn '[inputs | split("\t") | {key: .[0], value: (.[2] | tonumber)}] | from_entries')
  fi
  jq -s --argjson ex "$exact" '
    group_by(.step) | map({key: .[0].step, value: {
      calls: length, bytes: (map(.result_bytes) | add), est: (map(.est_tokens) | add),
      exact: (if ($ex | length) > 0 then (map($ex[.seq | tostring] // 0) | add) else null end)
    }}) | from_entries' "$d/calls.jsonl"
}
B='{}' A='{}'
[ "$S_BEFORE" = ok ] && B=$(totals before)
[ "$S_AFTER" = ok ] && A=$(totals after)  # a failed run's numbers mean nothing

DIFFS=0 DIFF_LIST=""
if [ "$S_BEFORE" = ok ] && [ "$S_COMPAT" = ok ]; then
  DIFF_LIST=$(diff -rq "$OUT/before/payloads" "$OUT/compat/payloads" || true)
  DIFFS=$(printf '%s' "$DIFF_LIST" | grep -c . || true)
fi

{
  echo "# Token bench: base \`$BASE\` ($(git rev-parse --short "$BASE")) vs working tree ($(git rev-parse --short HEAD)$(git diff --quiet || echo '+dirty'))"
  echo
  echo "$TASKS tasks, $DOC B per doc, before scenario \`$BEFORE\`. Runs: before=$S_BEFORE, after=$S_AFTER, compat=$S_COMPAT."
  echo
  jq -rn --argjson b "$B" --argjson a "$A" '
    def pct(x; y): if x > 0 then (((y - x) * 1000 / x | round) / 10 | tostring) + "%" else "n/a" end;
    def row(n; x; y): "| \(n) | \(x.calls // "–") | \(y.calls // "–") | \(x.est // "–") | \(y.est // "–") | \(if (x.est // null) != null and (y.est // null) != null then pct(x.est; y.est) else "–" end) | \(x.exact // "–") | \(y.exact // "–") | \(if (x.exact // null) != null and (y.exact // null) != null then pct(x.exact; y.exact) else "–" end) |";
    def sum(o): {calls: ([o[].calls] | add), est: ([o[].est] | add),
                 exact: (if ([o[].exact] | all(. != null)) and (o | length) > 0 then ([o[].exact] | add) else null end)};
    "| step | calls before | calls after | est. tokens before | est. tokens after | Δ est. | exact before | exact after | Δ exact |",
    "|---|---:|---:|---:|---:|---:|---:|---:|---:|",
    (["writes","tasks","checklist","analyze","implement","converge"][] as $s | row($s; $b[$s] // {}; $a[$s] // {})),
    row("**total**"; sum($b); sum($a))'
  echo
  echo "est. tokens = ceil(bytes / 4); exact = count_tokens minus the per-request overhead (only with --exact)."
  echo
  if [ "$S_BEFORE" = ok ] && [ "$S_COMPAT" = ok ]; then
    echo "**compat**: $DIFFS payload(s) differ between \`before\` and \`compat\` (must be 0)."
    [ "$DIFFS" = 0 ] || { echo; echo '```'; echo "$DIFF_LIST"; echo '```'; }
  else
    echo "**compat**: not checked (a baseline run failed)."
  fi
} > "$OUT/report.md"
cat "$OUT/report.md"

# Exit status for scripts and CI: 1 when a run failed or compat differs.
[ "$S_BEFORE" = ok ] && [ "$S_AFTER" = ok ] && [ "$S_COMPAT" = ok ] && [ "$DIFFS" = 0 ] || exit 1
