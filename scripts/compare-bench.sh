#!/usr/bin/env bash
# Compare ways of working on the SAME input: a plain Claude Code session,
# Spec Kit, superpowers and Plan Atlas. Every run starts from a copy of
# bench/compare/fixture (a tiny Python shop library) and gets the same request
# (bench/compare/request.md) followed by one sentence naming the method and
# the same autonomy sentence. After the run, the hidden acceptance tests
# (bench/compare/hidden/, never visible to the agent) are copied in and run.
#
# Each method is installed into the temporary repository only (project
# scope), nothing into ~/.claude:
#   plain       nothing
#   speckit     `specify init --here --integration claude` (Spec Kit skills)
#   superpowers the plugin directory, loaded with --plugin-dir
#   plan-atlas  `plan-atlas setup` into a scratch config, its skills and hooks
#               copied to the repository's .claude/, the MCP server passed
#               with --mcp-config
#
# Usage: scripts/compare-bench.sh [--model claude-opus-5-5] [--provider anthropic|deepseek]
#          [--runs 2] [--budget 8] [--methods "plain speckit superpowers plan-atlas"]
#          [--superpowers DIR] [--specify PATH] [--skills DIR] [--out target/compare-bench]
# --skills DIR replaces the Plan Atlas skills `plan-atlas setup` installed with
# the skill folders in DIR (an A/B of skill versions on the same binary).
# --provider deepseek needs DEEPSEEK_API_KEY (cost is then reported as n/a).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MODEL=claude-opus-5-5 PROVIDER=anthropic RUNS=2 BUDGET=8
METHODS="plain speckit superpowers plan-atlas" SUPERPOWERS="" SPECIFY="specify" SKILLS=""
OUT="$ROOT/target/compare-bench"
while [ $# -gt 0 ]; do
  case "$1" in
    --model) MODEL="$2"; shift 2 ;;
    --provider) PROVIDER="$2"; shift 2 ;;
    --runs) RUNS="$2"; shift 2 ;;
    --budget) BUDGET="$2"; shift 2 ;;
    --methods) METHODS="$2"; shift 2 ;;
    --superpowers) SUPERPOWERS="$2"; shift 2 ;;
    --specify) SPECIFY="$2"; shift 2 ;;
    --skills) SKILLS="$2"; shift 2 ;;
    --out) OUT="$2"; shift 2 ;;
    *) echo "unknown argument $1" >&2; exit 2 ;;
  esac
done
mkdir -p "$OUT"; OUT="$(cd "$OUT" && pwd)"
FIX="$ROOT/bench/compare"
CLAUDE_HOME="${CLAUDE_CONFIG_DIR:-$HOME/.claude}"

PROVIDER_ENV=()
case "$PROVIDER" in
  anthropic) ;;
  deepseek)
    [ -n "${DEEPSEEK_API_KEY:-}" ] || { echo "--provider deepseek needs DEEPSEEK_API_KEY" >&2; exit 2; }
    PROVIDER_ENV=(ANTHROPIC_BASE_URL=https://api.deepseek.com/anthropic
      "ANTHROPIC_AUTH_TOKEN=$DEEPSEEK_API_KEY" ANTHROPIC_API_KEY=
      "ANTHROPIC_MODEL=$MODEL" "ANTHROPIC_DEFAULT_HAIKU_MODEL=$MODEL"
      "ANTHROPIC_DEFAULT_SONNET_MODEL=$MODEL" "ANTHROPIC_DEFAULT_OPUS_MODEL=$MODEL"
      "ANTHROPIC_SMALL_FAST_MODEL=$MODEL" CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1) ;;
  *) echo "unknown --provider $PROVIDER" >&2; exit 2 ;;
esac
case " $METHODS " in *" superpowers "*)
  [ -f "$SUPERPOWERS/skills/using-superpowers/SKILL.md" ] || { echo "--superpowers must point at the superpowers plugin directory" >&2; exit 2; } ;;
esac
case " $METHODS " in *" plan-atlas "*) cargo build -q --manifest-path "$ROOT/Cargo.toml" --bin plan-atlas ;; esac
PA_BIN="$ROOT/target/debug/plan-atlas"

COMMON="Work autonomously until the request is fully done; I am not available to answer questions. When a skill or command tells you to ask me, wait for my approval or offer choices, pick the recommended or most reasonable option yourself and continue. Skip optional steps. You may commit to git."
method_line() {
  case "$1" in
    plain) echo "" ;;
    speckit) echo "Use the Spec Kit workflow for this: speckit-specify, speckit-plan, speckit-tasks, then speckit-implement." ;;
    superpowers) echo "Use the superpowers workflow for this: brainstorming, writing-plans, then executing-plans (or subagent-driven-development)." ;;
    plan-atlas) echo "Use the Plan Atlas workflow for this: atlas-specify, atlas-plan, atlas-tasks, atlas-implement, then atlas-converge." ;;
  esac
}

one_run() { # one_run <method> <n>
  local m="$1" n="$2" tag="$1-$2"
  local dir; dir="$(mktemp -d)"
  local repo="$dir/shop" home="$dir/plan-atlas-home"
  cp -r "$FIX/fixture" "$repo"
  (cd "$repo" && git init -q && git add -A && git -c user.email=b@b -c user.name=bench commit -qm init)
  local extra=() mcp='{"mcpServers":{}}' envs=()
  case "$m" in
    speckit)
      (cd "$repo" && "$SPECIFY" init --here --force --non-interactive --integration claude >/dev/null 2>&1 \
        && git add -A && git -c user.email=b@b -c user.name=bench commit -qm "spec kit") ;;
    superpowers) extra=(--plugin-dir "$SUPERPOWERS") ;;
    plan-atlas)
      mkdir -p "$home" "$dir/cc" "$repo/.claude"
      # setup writes skills and hooks into the scratch config; its `claude mcp
      # add` (if any) lands there too and is not used.
      CLAUDE_CONFIG_DIR="$dir/cc" PLAN_ATLAS_HOME="$home" PATH="$(dirname "$PA_BIN"):$PATH" \
        "$PA_BIN" setup -y >"$dir/setup.log" 2>&1 || true
      cp -r "$dir/cc/skills" "$repo/.claude/"
      [ -z "$SKILLS" ] || cp -r "$SKILLS"/. "$repo/.claude/skills/"
      jq '{hooks: .hooks}' "$dir/cc/settings.json" > "$repo/.claude/settings.json"
      (cd "$repo" && git add -A && git -c user.email=b@b -c user.name=bench commit -qm "plan atlas")
      mcp=$(jq -cn --arg bin "$PA_BIN" --arg home "$home" \
        '{mcpServers: {"plan-atlas": {command: $bin, args: ["mcp"], env: {PLAN_ATLAS_HOME: $home}}}}')
      envs=("PLAN_ATLAS_HOME=$home") ;;
  esac
  local prompt; prompt="$(cat "$FIX/request.md")"$'\n\n'"$(method_line "$m")"$'\n\n'"$COMMON"
  local start; start=$(date +%s)
  (cd "$repo" && env "${PROVIDER_ENV[@]}" "${envs[@]}" claude -p "$prompt" --model "$MODEL" \
      --max-budget-usd "$BUDGET" --mcp-config "$mcp" --strict-mcp-config --setting-sources project \
      "${extra[@]}" --allowedTools "mcp__plan-atlas__*" Bash Read Edit Write MultiEdit Glob Grep \
      Skill Agent Task TodoWrite \
      --output-format json > "$OUT/$tag.json" 2>"$OUT/$tag.err") || true
  echo $(( $(date +%s) - start )) > "$OUT/$tag.secs"

  # Tokens: the session transcript plus its subagents' transcripts.
  local sid; sid=$(jq -r '.session_id // empty' "$OUT/$tag.json" 2>/dev/null || true)
  [[ "$sid" =~ ^[A-Za-z0-9-]+$ ]] || sid=""
  rm -f "$OUT/$tag.tsv"
  if [ -n "$sid" ]; then
    local tr; tr=$(ls "$CLAUDE_HOME"/projects/*/"$sid".jsonl 2>/dev/null | head -1 || true)
    if [ -n "$tr" ]; then
      local files=("$tr"); local sub="${tr%.jsonl}"
      [ -d "$sub" ] && while IFS= read -r f; do files+=("$f"); done < <(find "$sub" -name '*.jsonl')
      "$ROOT/scripts/session-tokens.sh" "${files[@]}" > "$OUT/$tag.tsv" 2>>"$OUT/$tag.err" || rm -f "$OUT/$tag.tsv"
      cat "${files[@]}" > "$OUT/$tag.jsonl"
      rm -rf "$tr" "$sub"; rmdir "$(dirname "$tr")" 2>/dev/null || true
    fi
  fi

  # Quality: completeness score from the agent's own work (bench/compare/score.py),
  # then the hidden acceptance tests.
  python3 "$FIX/score.py" --repo "$repo" --home "$home" > "$OUT/$tag.score.json" 2>>"$OUT/$tag.err" || echo '{}' > "$OUT/$tag.score.json"
  (cd "$repo" && timeout 120 python3 -m unittest >"$OUT/$tag.own" 2>&1) && echo pass > "$OUT/$tag.ownok" || echo fail > "$OUT/$tag.ownok"
  cp "$FIX/hidden/test_acceptance_hidden.py" "$repo/tests/" 2>/dev/null || { mkdir -p "$repo/tests"; cp "$FIX/hidden/test_acceptance_hidden.py" "$repo/tests/"; }
  (cd "$repo" && timeout 120 python3 -m unittest tests.test_acceptance_hidden >"$OUT/$tag.hidden" 2>&1) || true
  local ran failed
  ran=$(grep -oE '^Ran [0-9]+' "$OUT/$tag.hidden" | grep -oE '[0-9]+' || echo 0)
  failed=$(grep -oE '(failures|errors)=[0-9]+' "$OUT/$tag.hidden" | grep -oE '[0-9]+' | paste -sd+ | bc 2>/dev/null || echo 0)
  [ "$ran" = 0 ] && echo "0/21" > "$OUT/$tag.score" || echo "$(( ran - ${failed:-0} ))/$ran" > "$OUT/$tag.score"
  (cd "$repo" && git ls-files --others --exclude-standard; git diff --name-only HEAD~0 2>/dev/null; git log --name-only --format= 2>/dev/null) \
    | sort -u > "$OUT/$tag.files"
  # Keep what the agent produced for review: the repository and the Plan Atlas home.
  rm -rf "$OUT/$tag-work"; mkdir -p "$OUT/$tag-work"
  cp -r "$repo" "$OUT/$tag-work/repo"; [ -d "$home" ] && cp -r "$home" "$OUT/$tag-work/plan-atlas-home"
  rm -rf "$dir"
}

for n in $(seq 1 "$RUNS"); do
  pids=()
  for m in $METHODS; do
    echo "run $n: $m ..." >&2
    one_run "$m" "$n" & pids+=($!)
  done
  wait "${pids[@]}"
done

python3 "$FIX/report.py" --out "$OUT" --methods "$METHODS" --runs "$RUNS" --model "$MODEL" --provider "$PROVIDER" > "$OUT/report.md"
cat "$OUT/report.md"
