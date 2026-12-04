#!/usr/bin/env bash
# Exact token count of every payload of a token_bench run, with Anthropic's
# count_tokens endpoint. Writes <run-dir>/tokens.tsv (seq, tool, tokens).
# Credentials: `ant auth login` (preferred) or ANTHROPIC_API_KEY.
# The fixed per-request overhead (a one-character message) is subtracted.
set -euo pipefail

RUN="${1:?usage: count-tokens.sh <run-dir>}"
MODEL="${TOKEN_MODEL:-claude-opus-5-5}"
[ -d "$RUN/payloads" ] || { echo "no payloads in $RUN" >&2; exit 2; }

if command -v ant >/dev/null 2>&1 && ant auth status 2>/dev/null | grep -q '(active)'; then
  MODE=ant
elif [ -n "${ANTHROPIC_API_KEY:-}" ]; then
  MODE=curl
else
  echo "no credentials: run 'ant auth login' or set ANTHROPIC_API_KEY" >&2
  exit 3
fi

count() { # count <file>
  if [ "$MODE" = ant ]; then
    ant messages count-tokens --model "$MODEL" \
      --message "{role: user, content: \"@$1\"}" --transform input_tokens -r
  else
    jq -Rs --arg m "$MODEL" '{model: $m, messages: [{role: "user", content: .}]}' "$1" |
      curl -sS https://api.anthropic.com/v1/messages/count_tokens \
        -H "x-api-key: $ANTHROPIC_API_KEY" -H "anthropic-version: 2023-06-01" \
        -H "content-type: application/json" -d @- | jq -er '.input_tokens'
  fi
}
# count with 3 attempts; prints an integer or fails (a failed count must never
# read as 0 tokens).
count_retry() { # count_retry <file>
  local n i
  for i in 1 2 3; do
    n="$(count "$1" 2>/dev/null || true)"
    if [[ "$n" =~ ^[0-9]+$ ]]; then echo "$n"; return 0; fi
    sleep "$i"
  done
  echo "count-tokens: could not count $1" >&2
  return 1
}
export -f count count_retry
export MODE MODEL

TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
printf 'x' > "$TMP/x.txt"
BASE="$(count_retry "$TMP/x.txt")"

: > "$TMP/out.tsv"
for f in "$RUN"/payloads/*.txt; do echo "$f"; done |
  xargs -P4 -I{} bash -c 'n=$(count_retry "{}") || exit 255; b=$(basename "{}" .txt); printf "%s\t%s\t%s\n" "${b%%-*}" "${b#*-}" "$n"' >> "$TMP/out.tsv"

{
  printf 'seq\ttool\ttokens\n'
  sort -n "$TMP/out.tsv" | awk -F'\t' -v base="$BASE" -v OFS='\t' '{ t = $3 - base; if (t < 0) t = 0; print $1 + 0, $2, t }'
} > "$RUN/tokens.tsv"
echo "wrote $RUN/tokens.tsv (overhead $BASE tokens subtracted)"
