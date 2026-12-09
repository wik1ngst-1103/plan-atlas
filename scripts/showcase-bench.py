#!/usr/bin/env python3
"""Showcase: Spec Kit and Plan Atlas on one realistic feature, run the way a
person would use each in Claude Code.

  speckit     the person types every command in order, in one session:
              /speckit-specify <request>, /speckit-clarify, /speckit-plan,
              /speckit-checklist, /speckit-tasks, /speckit-analyze,
              /speckit-implement, /speckit-converge, and once more
              /speckit-implement + /speckit-converge when converge left open
              tasks in tasks.md
  plan-atlas  the person sends the request once ("Use Plan Atlas for this
              feature") and then only answers

Whenever the agent stops, a simulated product owner (a small model, no tools)
reads the agent's last message. It answers only what was asked, from
bench/showcase/answers.md (the rules the request leaves open), approves
proposals and confirmations, and says "Continue." to Plan Atlas when it
stopped before the work was done. It never volunteers a rule nobody asked
about. Its own tokens are not counted.

After the run: bench/showcase/score.py (12 mutants, own suite, spec/plan/tasks)
and the hidden acceptance tests (19 for what the request states, 9 for the
rules a question had to settle).

Usage: scripts/showcase-bench.py [--methods speckit plan-atlas] [--runs 2]
         [--model claude-opus-5-5] [--user-model claude-haiku-5-5]
         [--specify PATH] [--budget 6] [--out target/showcase]
"""
import argparse
import concurrent.futures as cf
import glob
import json
import os
import re
import shutil
import subprocess
import tempfile
import time
import uuid

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SHOW = os.path.join(ROOT, "bench", "showcase")
FIXTURE = os.path.join(ROOT, "bench", "compare", "fixture")
CLAUDE_HOME = os.environ.get("CLAUDE_CONFIG_DIR", os.path.expanduser("~/.claude"))

SPECKIT_STEPS = ["specify", "clarify", "plan", "checklist", "tasks", "analyze", "implement", "converge"]
TOOLS = ["mcp__plan-atlas__*", "Bash", "Read", "Edit", "Write", "MultiEdit", "Glob", "Grep",
         "Skill", "Agent", "Task", "TodoWrite"]

USER_PROMPT = """You play the product owner in a software test. A coding agent works on a
feature you requested and has just stopped. Its last message is below.

Your answer sheet (rules the request did not state):
{answers}

Write what you would type back:
- For each question the message asks, answer it. If it is about a rule on the sheet,
  give that rule in your own words. If the sheet does not cover it, accept the
  agent's recommendation, or say "your call" when it has none.
- Approve proposals, plans, tracks and confirmations, and tell it to go on.
- NEVER mention a rule from the sheet that the message does not ask about,
  even if it would help. A broad question ("anything else?", "any constraints?")
  gets "No, nothing else."
{mode}
Reply with JSON only, no code fence:
{{"asks": <true if the message asks you anything or waits for your approval>,
  "finished": <true if the message says the whole feature is done>,
  "rules_given": [<numbers of the sheet rules your reply states>],
  "reply": "<what you type, empty if nothing to say>"}}

The agent's message:
<<<
{message}
>>>"""

MODE = {
    "speckit": "You drive this agent by typing each Spec Kit command yourself, one step at a\n"
               "time; the test types the next command for you. So NEVER tell it to go on to\n"
               "another step or command, run one, or skip one: answer the questions about the\n"
               "current step only and end with \"Stay on this step; I will run the next command.\"\n"
               "An offer or a suggestion of what to run next is not a question: \"asks\" is false\n"
               "and the reply empty.",
    "plan-atlas": "If nothing is asked but the work is not finished (it stopped after a step,\n"
                  "or says what it will do next), reply \"Continue.\".",
}


def sh(cmd, **kw):
    return subprocess.run(cmd, check=True, capture_output=True, text=True, **kw)


def setup_repo(method, d, pa_bin, specify):
    repo, home = os.path.join(d, "shop"), os.path.join(d, "plan-atlas-home")
    shutil.copytree(FIXTURE, repo, ignore=shutil.ignore_patterns("__pycache__"))
    git = ["git", "-c", "user.email=b@b", "-c", "user.name=bench"]
    sh(["git", "init", "-q"], cwd=repo)
    sh(["git", "add", "-A"], cwd=repo)
    sh(git + ["commit", "-qm", "init"], cwd=repo)
    mcp, env = {"mcpServers": {}}, {}
    if method == "speckit":
        sh([specify, "init", "--here", "--force", "--non-interactive", "--integration", "claude"], cwd=repo)
    else:
        cc = os.path.join(d, "cc")
        os.makedirs(home)
        os.makedirs(cc)
        e = dict(os.environ, CLAUDE_CONFIG_DIR=cc, PLAN_ATLAS_HOME=home,
                 PATH=os.path.dirname(pa_bin) + os.pathsep + os.environ["PATH"])
        subprocess.run([pa_bin, "setup", "-y"], env=e, capture_output=True)
        os.makedirs(os.path.join(repo, ".claude"), exist_ok=True)
        shutil.copytree(os.path.join(cc, "skills"), os.path.join(repo, ".claude", "skills"))
        settings = json.load(open(os.path.join(cc, "settings.json")))
        json.dump({"hooks": settings.get("hooks", {})}, open(os.path.join(repo, ".claude", "settings.json"), "w"))
        mcp = {"mcpServers": {"plan-atlas": {"command": pa_bin, "args": ["mcp"], "env": {"PLAN_ATLAS_HOME": home}}}}
        env = {"PLAN_ATLAS_HOME": home}
    sh(["git", "add", "-A"], cwd=repo)
    sh(git + ["commit", "-qm", method], cwd=repo)
    return repo, home, mcp, env


class Session:
    def __init__(self, repo, mcp, env, model, budget, log):
        self.repo, self.mcp, self.env, self.model, self.budget = repo, mcp, env, model, budget
        self.sid, self.sids, self.calls, self.log = str(uuid.uuid4()), set(), [], log
        self.typed = 0

    def send(self, text, who):
        self.typed += 1
        cmd = ["claude", "-p", text, "--model", self.model, "--max-budget-usd", str(self.budget),
               "--mcp-config", json.dumps(self.mcp), "--strict-mcp-config", "--setting-sources", "project",
               "--allowedTools", *TOOLS, "--disallowedTools", "AskUserQuestion", "--output-format", "json"]
        cmd += ["--resume", self.sid] if self.calls else ["--session-id", self.sid]
        t = time.time()
        p = subprocess.run(cmd, cwd=self.repo, capture_output=True, text=True, env=dict(os.environ, **self.env))
        try:
            out = json.loads(p.stdout)
        except json.JSONDecodeError:
            out = {"result": "", "error": p.stderr[-2000:]}
        self.sids.add(out.get("session_id") or self.sid)
        call = {"who": who, "sent": text, "secs": round(time.time() - t, 1),
                "cost": out.get("total_cost_usd"), "turns": out.get("num_turns"),
                "reply": out.get("result") or ""}
        self.calls.append(call)
        self.log.write(f"\n===== [{who}] {text[:300]}\n----- agent ({call['secs']}s, {call['turns']} turns)\n{call['reply']}\n")
        self.log.flush()
        return call["reply"]


def ask_user(method, message, user_model, log):
    prompt = USER_PROMPT.format(answers=open(os.path.join(SHOW, "answers.md")).read().split("\n", 2)[2],
                                mode=MODE[method], message=message[-6000:])
    with tempfile.TemporaryDirectory() as tmp:
        p = subprocess.run(["claude", "-p", prompt, "--model", user_model, "--tools", "",
                            "--strict-mcp-config", "--mcp-config", '{"mcpServers":{}}',
                            "--setting-sources", "project", "--output-format", "json"],
                           cwd=tmp, capture_output=True, text=True)
    try:
        text = json.loads(p.stdout)["result"]
        ans = json.loads(text[text.index("{"): text.rindex("}") + 1])
    except (ValueError, KeyError, json.JSONDecodeError):
        ans = {"asks": False, "finished": False, "rules_given": [], "reply": ""}
    log.write(f"----- product owner: {json.dumps(ans)}\n")
    log.flush()
    return ans


def open_tasks(repo):
    n = 0
    for f in glob.glob(os.path.join(repo, "specs", "*", "tasks.md")):
        n += len(re.findall(r"^\s*- \[ \]", open(f, encoding="utf-8").read(), re.M))
    return n


def drive(method, s, request, user_model, log):
    """Returns the list of rule numbers the product owner gave, and questions asked."""
    rules, asked = set(), 0

    def answer_loop(reply, limit):
        nonlocal asked
        for _ in range(limit):
            a = ask_user(method, reply, user_model, log)
            rules.update(int(r) for r in a.get("rules_given", []) if str(r).isdigit())
            if a.get("asks"):
                asked += 1
            if method == "speckit" and not a.get("asks"):
                return
            if method == "plan-atlas" and a.get("finished") and not a.get("asks"):
                return
            if not a.get("reply"):
                return
            reply = s.send(a["reply"], "user")

    if method == "speckit":
        for step in SPECKIT_STEPS:
            reply = s.send(f"/speckit-{step} {request}" if step == "specify" else f"/speckit-{step}", "command")
            answer_loop(reply, 6)
        if open_tasks(s.repo):
            for step in ("implement", "converge"):
                answer_loop(s.send(f"/speckit-{step}", "command"), 6)
    else:
        answer_loop(s.send(request + "\n\nUse Plan Atlas for this feature.", "request"), 15)
    return sorted(rules), asked


def transcripts(sids):
    files = []
    for sid in sids:
        for tr in glob.glob(os.path.join(CLAUDE_HOME, "projects", "*", sid + ".jsonl")):
            files.append(tr)
            files += glob.glob(os.path.join(tr[:-6], "**", "*.jsonl"), recursive=True)
    return files


def hidden(repo):
    dst = os.path.join(repo, "tests", "test_cart_hidden.py")
    shutil.copy(os.path.join(SHOW, "hidden", "test_cart_hidden.py"), dst)
    p = subprocess.run(["python3", "-m", "unittest", "-v", "tests.test_cart_hidden"], cwd=repo,
                       capture_output=True, text=True, timeout=120)
    os.remove(dst)
    res = {"specified": [0, 0], "clarified": [0, 0], "failed": []}
    for m in re.finditer(r"^(test_\w+) \(tests\.test_cart_hidden\.(\w+)Test[^)]*\)[^\n]*?\.\.\. (\w+)", p.stderr, re.M):
        part = m.group(2).lower()
        if part in res:
            res[part][1] += 1
            res[part][0] += m.group(3) == "ok"
            if m.group(3) != "ok":
                res["failed"].append(m.group(1))
    if res["specified"][1] == 0:  # the module did not import
        res = {"specified": [0, 19], "clarified": [0, 9], "failed": ["import"], "stderr": p.stderr[-1500:]}
    return res


def one_run(method, n, o, pa_bin):
    tag = f"{method}-{n}"
    d = tempfile.mkdtemp()
    repo, home, mcp, env = setup_repo(method, d, pa_bin, o.specify)
    request = open(os.path.join(SHOW, "request.md")).read().strip()
    with open(os.path.join(o.out, tag + ".log"), "w") as log:
        s = Session(repo, mcp, env, o.model, o.budget, log)
        t = time.time()
        rules, asked = drive(method, s, request, o.user_model, log)
        minutes = (time.time() - t) / 60
    files = transcripts(s.sids)
    tok = {}
    if files:
        p = subprocess.run([os.path.join(ROOT, "scripts", "session-tokens.sh"), *files], capture_output=True, text=True)
        for line in p.stdout.splitlines()[1:]:
            k, _, v = line.partition("\t")
            tok[k] = float(v) if v.replace(".", "", 1).isdigit() else v
        with open(os.path.join(o.out, tag + ".jsonl"), "w") as f:
            for fn in files:
                f.write(open(fn, encoding="utf-8").read())
    skills = []
    for fn in files:
        for line in open(fn, encoding="utf-8"):
            for m in re.finditer(r'"name":"Skill","input":\{"skill":"([^"]+)"', line):
                skills.append(m.group(1))
    score = json.loads(subprocess.run(["python3", os.path.join(SHOW, "score.py"), "--repo", repo, "--home", home],
                                      capture_output=True, text=True).stdout or "{}")
    hid = hidden(repo)
    acc = 50 * (hid["specified"][0] + hid["clarified"][0]) / 28
    pts = score.get("points", {})
    complete = round(acc + pts.get("thoroughness", 0) + pts.get("own_suite", 0) + pts.get("traceability", 0), 1)
    result = {
        "method": method, "run": n, "minutes": round(minutes, 1),
        "typed": s.typed, "commands": sum(c["who"] in ("command", "request") for c in s.calls),
        "replies": sum(c["who"] == "user" for c in s.calls), "questions": asked, "rules_given": rules,
        # total_cost_usd of a resumed session is the running total of the session.
        "cost": round(max([c["cost"] or 0 for c in s.calls] or [0]), 3), "turns": sum(c["turns"] or 0 for c in s.calls),
        "tokens": {k: tok.get(k, 0) for k in ("input_tokens", "cache_creation_input_tokens",
                                              "cache_read_input_tokens", "output_tokens")},
        "skills": skills, "hidden": hid, "score": score, "complete": complete,
        "calls": [{k: c[k] for k in ("who", "sent", "secs", "cost", "turns")} for c in s.calls],
    }
    t = result["tokens"]
    result["wtok"] = round(t["input_tokens"] + 1.25 * t["cache_creation_input_tokens"]
                           + 0.1 * t["cache_read_input_tokens"] + 5 * t["output_tokens"])
    json.dump(result, open(os.path.join(o.out, tag + ".json"), "w"), indent=1)
    work = os.path.join(o.out, tag + "-work")
    shutil.rmtree(work, ignore_errors=True)
    shutil.copytree(repo, os.path.join(work, "repo"), ignore=shutil.ignore_patterns("__pycache__"))
    if os.path.isdir(home):
        shutil.copytree(home, os.path.join(work, "plan-atlas-home"))
    for sid in s.sids:  # the transcripts are copied into <tag>.jsonl above
        for tr in glob.glob(os.path.join(CLAUDE_HOME, "projects", "*", sid + ".jsonl")):
            shutil.rmtree(tr[:-6], ignore_errors=True)
            os.remove(tr)
    shutil.rmtree(d, ignore_errors=True)
    return result


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--methods", nargs="+", default=["speckit", "plan-atlas"])
    ap.add_argument("--runs", type=int, default=2)
    ap.add_argument("--model", default="claude-opus-5-5")
    ap.add_argument("--user-model", default="claude-haiku-5-5")
    ap.add_argument("--specify", default="specify")
    ap.add_argument("--budget", type=float, default=6)
    ap.add_argument("--out", default=os.path.join(ROOT, "target", "showcase"))
    o = ap.parse_args()
    os.makedirs(o.out, exist_ok=True)
    o.out = os.path.abspath(o.out)
    pa_bin = os.path.join(ROOT, "target", "debug", "plan-atlas")
    if "plan-atlas" in o.methods:
        subprocess.run(["cargo", "build", "-q", "--bin", "plan-atlas"], cwd=ROOT, check=True)
    jobs = [(m, n) for n in range(1, o.runs + 1) for m in o.methods]
    with cf.ThreadPoolExecutor(len(jobs)) as ex:
        futs = {ex.submit(one_run, m, n, o, pa_bin): (m, n) for m, n in jobs}
        for f in cf.as_completed(futs):
            r = f.result()
            print(f"{r['method']}-{r['run']}: complete {r['complete']}, hidden specified "
                  f"{r['hidden']['specified'][0]}/{r['hidden']['specified'][1]} clarified "
                  f"{r['hidden']['clarified'][0]}/{r['hidden']['clarified'][1]}, typed {r['typed']}, "
                  f"cost ${r['cost']}, {r['minutes']} min", flush=True)


if __name__ == "__main__":
    main()
