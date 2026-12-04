#!/usr/bin/env bash
# End-to-end A/B of the implement step with real Claude Code, kept cheap:
# a small seeded feature (default 3 tasks that each append one line to a
# file, no checklist step so the implement gate is open), a small model, a
# dollar cap per run. For each variant the plan-atlas
# binary AND the atlas-* skills come from the same revision:
#   before = <base> (default origin/main), after = the working tree.
# Nothing is installed into ~/.claude: the MCP server is passed with
# --mcp-config and the skills live in the temporary repository's .claude/.
# Usage: scripts/e2e-bench.sh [--base origin/main] [--tasks 3] [--runs 1]
#                             [--model haiku] [--budget 1.00] [--out target/e2e-bench]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BASE=origin/main TASKS=3 RUNS=1 MODEL=haiku BUDGET=1.00 OUT="$ROOT/target/e2e-bench"
while [ $# -gt 0 ]; do
  case "$1" in
    --base) BASE="$2"; shift 2 ;;
    --tasks) TASKS="$2"; shift 2 ;;
    --runs) RUNS="$2"; shift 2 ;;
    --model) MODEL="$2"; shift 2 ;;
    --budget) BUDGET="$2"; shift 2 ;;
    --out) OUT="$2"; shift 2 ;;
    *) echo "unknown argument $1" >&2; exit 2 ;;
  esac
done
cd "$ROOT"
mkdir -p "$OUT"; OUT="$(cd "$OUT" && pwd)"

# Personal skills of the same name would shadow the variant's project skills
# and make both variants run the installed ones: refuse instead of measuring
# nothing. (Run on a machine without `plan-atlas setup`, or move them aside.)
CLAUDE_HOME="${CLAUDE_CONFIG_DIR:-$HOME/.claude}"
if ls -d "$CLAUDE_HOME"/skills/atlas-* >/dev/null 2>&1; then
  echo "e2e-bench: $CLAUDE_HOME/skills has atlas-* skills installed; they would shadow the skills under test" >&2
  exit 2
fi

WT_PARENT="$(mktemp -d)"; WT="$WT_PARENT/base"
RUN_DIRS=()
cleanup() {
  git worktree remove --force "$WT" >/dev/null 2>&1 || true
  rm -rf "$WT_PARENT" "${RUN_DIRS[@]}"
}
trap cleanup EXIT
git worktree add --detach "$WT" "$BASE" >/dev/null
(cd "$WT" && CARGO_TARGET_DIR="$ROOT/target/token-bench-base" cargo build -q --bin plan-atlas)
cargo build -q --bin plan-atlas --example token_bench
BENCH="$ROOT/target/debug/examples/token_bench"

PROMPT="Use the atlas-implement skill to implement every task of the Plan Atlas feature FEAT-bench-repo-001 (its plan is PLAN-bench-repo-001), one task at a time, then stop. Do not run atlas-converge."

one_run() { # one_run <variant> <bin> <skills-src> <n>
  local v="$1" bin="$2" skills="$3" n="$4"
  local dir; dir="$(mktemp -d)"; RUN_DIRS+=("$dir")
  local home="$dir/home" repo="$dir/bench-repo"
  mkdir -p "$home" "$repo/.claude/skills"
  (cd "$repo" && git init -q && touch notes.txt && git add notes.txt && git -c user.email=b@b -c user.name=bench commit -qm init)
  cp -r "$skills"/atlas-* "$repo/.claude/skills/"
  "$BENCH" --bin "$bin" --seed-only --home "$home" --repo "$repo" --tasks "$TASKS" --no-checklist >/dev/null
  jq -n --arg bin "$bin" --arg home "$home" \
    '{mcpServers: {"plan-atlas": {command: $bin, args: ["mcp"], env: {PLAN_ATLAS_HOME: $home}}}}' > "$dir/mcp.json"
  # Bash is granted without a sandbox: the seeded tasks only append a line to
  # notes.txt in the temporary repository, but the agent runs as you.
  (cd "$repo" && claude -p "$PROMPT" --model "$MODEL" --max-budget-usd "$BUDGET" \
      --mcp-config "$dir/mcp.json" --strict-mcp-config --setting-sources project \
      --allowedTools "mcp__plan-atlas__*" Bash Read Edit Write Skill \
      --output-format json > "$OUT/$v-$n.json" 2>"$OUT/$v-$n.err") || true
  # A failed run (no JSON, no transcript) is reported as failed, never fatal:
  # the other runs have been paid for.
  rm -f "$OUT/$v-$n.tsv" "$OUT/$v-$n.jsonl"
  local sid; sid=$(jq -r '.session_id // empty' "$OUT/$v-$n.json" 2>/dev/null || true)
  # The id becomes part of a path that is deleted below: accept only a plain
  # session id (letters, digits, hyphens), never "/", "." or glob characters.
  [[ "$sid" =~ ^[A-Za-z0-9-]+$ ]] || sid=""
  local tr=""
  [ -n "$sid" ] && tr=$(ls "$CLAUDE_HOME"/projects/*/"$sid".jsonl 2>/dev/null | head -1 || true)
  if [ -n "$tr" ]; then
    cp "$tr" "$OUT/$v-$n.jsonl"
    "$ROOT/scripts/session-tokens.sh" "$tr" > "$OUT/$v-$n.tsv" 2>>"$OUT/$v-$n.err" || rm -f "$OUT/$v-$n.tsv"
    # The copy is kept in $OUT; remove this run's own transcript (and its
    # project folder, only if nothing else is in it) from Claude's config.
    rm -f "$tr"
    rmdir "$(dirname "$tr")" 2>/dev/null || true
  fi
  grep -c ' done$' "$repo/notes.txt" > "$OUT/$v-$n.done" || echo 0 > "$OUT/$v-$n.done"
  rm -rf "$dir"
}

for n in $(seq 1 "$RUNS"); do
  echo "run $n: before ($BASE) ..." >&2
  one_run before "$ROOT/target/token-bench-base/debug/plan-atlas" "$WT/assets/skills" "$n"
  echo "run $n: after (working tree) ..." >&2
  one_run after "$ROOT/target/debug/plan-atlas" "$ROOT/assets/skills" "$n"
done

{
  echo "# E2E bench: $MODEL, $TASKS tasks, $RUNS run(s) per variant, base \`$BASE\` ($(git rev-parse --short "$BASE")) vs working tree ($(git rev-parse --short HEAD)$(git diff --quiet HEAD || echo '+dirty'))"
  echo
  echo "| variant | run | cost USD | input | cache write | cache read | output | plan-atlas result bytes | tasks done |"
  echo "|---|---:|---:|---:|---:|---:|---:|---:|---:|"
  for v in before after; do
    for n in $(seq 1 "$RUNS"); do
      j="$OUT/$v-$n.json" t="$OUT/$v-$n.tsv"
      val() { awk -F'\t' -v k="$1" '$1 == k { print $2 }' "$t" 2>/dev/null; }
      pa=$(awk -F'\t' '$1 ~ /^bytes:/ { s += $2 } END { print s + 0 }' "$t" 2>/dev/null || echo 0)
      [ -f "$t" ] || { echo "| $v | $n | failed (see $v-$n.err) | | | | | | $(cat "$OUT/$v-$n.done")/$TASKS |"; continue; }
      echo "| $v | $n | $(jq -r '.total_cost_usd // "?"' "$j" 2>/dev/null || echo "?") | $(val input_tokens) | $(val cache_creation_input_tokens) | $(val cache_read_input_tokens) | $(val output_tokens) | $pa | $(cat "$OUT/$v-$n.done")/$TASKS |"
    done
  done
  echo
  echo "Per-tool calls and bytes: \`$OUT/<variant>-<run>.tsv\`. Transcripts: \`$OUT/<variant>-<run>.jsonl\`."
} > "$OUT/report.md"
cat "$OUT/report.md"
