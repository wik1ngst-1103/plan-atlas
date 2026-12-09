#!/usr/bin/env python3
"""Minimal coding agent for e2e-bench.sh with models served over an
OpenAI-compatible Chat Completions API (OpenAI, DeepSeek, ...), for models
that cannot run inside Claude Code.

It gives the model what the workflow needs and nothing else:
  - every tool of the plan-atlas MCP server (stdio), named mcp__plan-atlas__<tool>
    as in Claude Code, so the skills read the same;
  - Skill(skill): returns .claude/skills/<skill>/SKILL.md of the repository;
  - Bash(command): runs in the repository, 120 s timeout, output capped.
The system prompt lists the skills (name and description), like Claude Code.

Prints the same TSV as session-tokens.sh (input = uncached prompt tokens,
cache read = cached prompt tokens, output includes reasoning) and writes the
whole conversation to --log.

Usage: agent-bench.py --base-url URL --model M --key-env VAR --bin PLAN_ATLAS
                      --home DIR --repo DIR --prompt TEXT --log FILE [--max-turns 120]
Standard library only.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.request

OUTPUT_CAP = 30000


class Mcp:
    def __init__(self, binary, home, cwd):
        env = dict(os.environ, PLAN_ATLAS_HOME=home)
        self.p = subprocess.Popen([binary, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.DEVNULL, cwd=cwd, env=env, text=True)
        self.next_id = 0
        self.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                    "clientInfo": {"name": "agent-bench", "version": "1"}})
        self.notify("notifications/initialized")

    def notify(self, method):
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "method": method}) + "\n")
        self.p.stdin.flush()

    def request(self, method, params):
        self.next_id += 1
        rid = self.next_id
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": rid, "method": method,
                                       "params": params}) + "\n")
        self.p.stdin.flush()
        while True:
            line = self.p.stdout.readline()
            if not line:
                raise RuntimeError("plan-atlas mcp exited")
            msg = json.loads(line)
            if msg.get("id") == rid:
                return msg

    def tools(self):
        return self.request("tools/list", {})["result"]["tools"]

    def call(self, name, args):
        msg = self.request("tools/call", {"name": name, "arguments": args})
        if "error" in msg:
            return "Error: " + json.dumps(msg["error"]), True
        res = msg["result"]
        text = "".join(c.get("text", "") for c in res.get("content", []))
        return text, bool(res.get("isError"))

    def close(self):
        self.p.stdin.close()
        self.p.wait(timeout=10)


def clean_schema(s):
    """Drop keys some OpenAI-compatible servers refuse in function parameters."""
    if isinstance(s, dict):
        return {k: clean_schema(v) for k, v in s.items() if k not in ("$schema", "title", "format")}
    if isinstance(s, list):
        return [clean_schema(v) for v in s]
    return s


def skills(repo):
    out = {}
    root = os.path.join(repo, ".claude", "skills")
    for name in sorted(os.listdir(root)) if os.path.isdir(root) else []:
        path = os.path.join(root, name, "SKILL.md")
        if os.path.isfile(path):
            text = open(path, encoding="utf-8").read()
            m = re.search(r"^description:\s*(.+)$", text, re.M)
            out[name] = (m.group(1).strip() if m else "", text)
    return out


def chat(base_url, key, body):
    req = urllib.request.Request(base_url.rstrip("/") + "/chat/completions",
                                 data=json.dumps(body).encode(),
                                 headers={"Authorization": "Bearer " + key,
                                          "Content-Type": "application/json"})
    for attempt in range(4):
        try:
            with urllib.request.urlopen(req, timeout=600) as r:
                return json.load(r)
        except urllib.error.HTTPError as e:
            detail = e.read().decode(errors="replace")[:500]
            if e.code in (429, 500, 502, 503) and attempt < 3:
                continue
            raise RuntimeError(f"HTTP {e.code}: {detail}") from None
    raise RuntimeError("unreachable")


def main():
    ap = argparse.ArgumentParser()
    for a in ("base-url", "model", "key-env", "bin", "home", "repo", "prompt", "log"):
        ap.add_argument("--" + a, required=True)
    ap.add_argument("--max-turns", type=int, default=120)
    o = ap.parse_args()
    key = os.environ.get(o.key_env)
    if not key:
        sys.exit(f"agent-bench: {o.key_env} is not set")

    mcp = Mcp(o.bin, o.home, o.repo)
    sk = skills(o.repo)
    tools = [{"type": "function", "function": {
        "name": "mcp__plan-atlas__" + t["name"], "description": t.get("description", ""),
        "parameters": clean_schema(t.get("inputSchema", {"type": "object"}))}} for t in mcp.tools()]
    tools.append({"type": "function", "function": {
        "name": "Skill", "description": "Load a skill: returns its instructions, which you then follow.",
        "parameters": {"type": "object", "properties": {"skill": {"type": "string"}},
                       "required": ["skill"]}}})
    tools.append({"type": "function", "function": {
        "name": "Bash", "description": "Run a shell command in the repository (bash -c, 120 s timeout).",
        "parameters": {"type": "object", "properties": {"command": {"type": "string"}},
                       "required": ["command"]}}})

    system = ("You are a coding agent working in the git repository at the current directory. "
              "Use the tools to do the work; do not ask the user questions. Every tool is already "
              "loaded: ignore instructions to load tools with ToolSearch. When a skill applies, call "
              "Skill first and follow its instructions.\n\nAvailable skills:\n" +
              "\n".join(f"- {n}: {d}" for n, (d, _) in sk.items()))
    messages = [{"role": "system", "content": system}, {"role": "user", "content": o.prompt}]
    usage = {"api_messages": 0, "prompt": 0, "cached": 0, "output": 0}
    calls, nbytes = {}, {}
    all_bytes = 0
    log = open(o.log, "w", encoding="utf-8")

    for _ in range(o.max_turns):
        resp = chat(o.base_url, key, {"model": o.model, "messages": messages, "tools": tools})
        u = resp.get("usage") or {}
        usage["api_messages"] += 1
        usage["prompt"] += u.get("prompt_tokens", 0)
        usage["cached"] += (u.get("prompt_tokens_details") or {}).get("cached_tokens", 0) \
            or u.get("prompt_cache_hit_tokens", 0)
        usage["output"] += u.get("completion_tokens", 0)
        msg = resp["choices"][0]["message"]
        keep = {"role": "assistant", "content": msg.get("content") or ""}
        if msg.get("tool_calls"):
            keep["tool_calls"] = msg["tool_calls"]
        if msg.get("reasoning_content") is not None:  # DeepSeek thinking mode expects it back
            keep["reasoning_content"] = msg["reasoning_content"]
        messages.append(keep)
        log.write(json.dumps({"assistant": keep, "usage": u}) + "\n")
        if not msg.get("tool_calls"):
            break
        for tc in msg["tool_calls"]:
            name = tc["function"]["name"]
            try:
                args = json.loads(tc["function"]["arguments"] or "{}")
            except json.JSONDecodeError:
                args = None
            if args is None:
                out = "Error: arguments are not valid JSON"
            elif name.startswith("mcp__plan-atlas__"):
                tool = name[len("mcp__plan-atlas__"):]
                out, _ = mcp.call(tool, args)
                calls[tool] = calls.get(tool, 0) + 1
                nbytes[tool] = nbytes.get(tool, 0) + len(out.encode())
            elif name == "Skill":
                s = sk.get(str(args.get("skill", "")).split(":")[-1])
                out = s[1] if s else "Error: unknown skill"
            elif name == "Bash":
                try:
                    r = subprocess.run(["bash", "-c", str(args.get("command", ""))], cwd=o.repo,
                                       capture_output=True, text=True, timeout=120)
                    out = (r.stdout + r.stderr)[:OUTPUT_CAP] + f"\n[exit {r.returncode}]"
                except subprocess.TimeoutExpired:
                    out = "Error: timed out after 120 s"
            else:
                out = "Error: unknown tool"
            all_bytes += len(out.encode())
            messages.append({"role": "tool", "tool_call_id": tc["id"], "content": out})
            log.write(json.dumps({"tool": name, "args": args, "result_bytes": len(out.encode())}) + "\n")
    log.close()
    mcp.close()

    rows = [("api_messages", usage["api_messages"]),
            ("input_tokens", usage["prompt"] - usage["cached"]),
            ("cache_creation_input_tokens", 0),
            ("cache_read_input_tokens", usage["cached"]),
            ("output_tokens", usage["output"]),
            ("tool_result_bytes_all", all_bytes)]
    for t in sorted(calls):
        rows += [("calls:" + t, calls[t]), ("bytes:" + t, nbytes[t])]
    print("metric\tvalue")
    for k, v in rows:
        print(f"{k}\t{v}")


if __name__ == "__main__":
    main()
