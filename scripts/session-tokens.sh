#!/usr/bin/env bash
# Token usage of Claude Code sessions, from their transcript files
# (~/.claude/projects/<project>/<session-id>.jsonl). Prints TSV:
#   usage totals (input, cache creation, cache read, output), counted once
#   per API message id (a message can be written on several lines as it
#   streams: the largest value of each field wins); then, per plan-atlas MCP tool, the number of calls
#   and the bytes of the tool results the model read.
# Usage: scripts/session-tokens.sh <session.jsonl>...
set -euo pipefail
[ $# -gt 0 ] || { echo "usage: session-tokens.sh <session.jsonl>..." >&2; exit 2; }

cat "$@" | jq -rs '
  def text: if type == "string" then . elif type == "array" then (map(.text? // "") | join("")) else "" end;
  (map(select(.type == "assistant" and .message.usage != null))
   | group_by(.message.id)
   | map(map(.message.usage) as $us
         | reduce ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens") as $k
             ({}; .[$k] = ($us | map(.[$k] // 0) | max)))) as $u
  | (map(select(.type == "assistant") | .message.content[]? | select(.type == "tool_use") | {key: .id, value: .name})
     | from_entries) as $names
  | (map(select(.type == "user") | .message.content | arrays | .[] | select(.type == "tool_result")
       | {tool: ($names[.tool_use_id] // "?"), bytes: (.content | text | utf8bytelength)})) as $results
  | ["metric", "value"],
    ["api_messages", ($u | length)],
    ["input_tokens", ($u | map(.input_tokens // 0) | add // 0)],
    ["cache_creation_input_tokens", ($u | map(.cache_creation_input_tokens // 0) | add // 0)],
    ["cache_read_input_tokens", ($u | map(.cache_read_input_tokens // 0) | add // 0)],
    ["output_tokens", ($u | map(.output_tokens // 0) | add // 0)],
    ["tool_result_bytes_all", ($results | map(.bytes) | add // 0)],
    ($results | map(select(.tool | startswith("mcp__plan-atlas__"))) | group_by(.tool)[]
      | ["calls:" + (.[0].tool | ltrimstr("mcp__plan-atlas__")), length],
        ["bytes:" + (.[0].tool | ltrimstr("mcp__plan-atlas__")), (map(.bytes) | add)])
  | @tsv'
