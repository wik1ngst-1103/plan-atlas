#!/usr/bin/env python3
"""Score one showcase run (bench/showcase): how complete the work is (0-100).

  acceptance   50  hidden acceptance tests passed / total
  thoroughness 25  mutation score of the agent's OWN tests: each of 12 mutants
                   of the reference implementation breaks one sentence of the
                   request; a mutant is killed when a test that passes on the
                   reference fails on it (tests that cannot run against the
                   reference, e.g. ones importing the agent's private names,
                   are left out instead of counting as kills)
  own_suite    10  `python3 -m unittest` passes on the agent's own code
  traceability 15  5 each: a written spec, a written plan, a task list
                   (looked for in the repository and in the Plan Atlas home)

Usage: score.py --repo DIR [--home DIR] > score.json
Run it BEFORE the hidden tests are copied into the repository.
Standard library only.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REFERENCE = open(os.path.join(HERE, "reference", "cart.py"), encoding="utf-8").read()

# (name, rule it breaks, old, new): one edit each. "clarified" rules come from
# answers.md, the others from the request.
MUTANTS = [
    ("order_ids_from_0", "specified", "self.next_order_id = 1", "self.next_order_id = 0"),
    ("anyone_creates_coupons", "specified", "if not user.is_admin:", "if False:"),
    ("percent_101_ok", "specified", "1 <= value <= 100", "1 <= value <= 101"),
    ("add_replaces_quantity", "specified", "new_qty = cart.get(product_id, 0) + quantity", "new_qty = quantity"),
    ("stock_not_reduced", "specified", "self.stock[p] -= q", "self.stock[p] -= 0"),
    ("orders_newest_first", "specified", "return [o for o in self.orders if", "return [o for o in reversed(self.orders) if"),
    ("codes_case_sensitive", "clarified", "key = code.upper()", "key = code"),
    ("add_ignores_stock", "clarified", "if new_qty > self.stock.get(product_id, 0):", "if False:"),
    ("percent_rounds_half_up", "clarified", "discount = subtotal * coupon.value // 100", "discount = round(subtotal * coupon.value / 100)"),
    ("discount_not_capped", "clarified", "discount = min(discount, subtotal)", "discount = discount"),
    ("expiry_exclusive", "clarified", "now > coupon.expires_at", "now >= coupon.expires_at"),
    ("checkout_skips_coupon_check", "clarified", "            self._check_coupon(coupon, now)\n        totals", "            pass\n        totals"),
]


def run_suite(repo, module_src=None):
    """Run the agent's suite on a copy of repo, optionally with shop/cart.py
    replaced. Returns ({test id: passed}, exit ok)."""
    with tempfile.TemporaryDirectory() as tmp:
        dst = os.path.join(tmp, "r")
        shutil.copytree(repo, dst, ignore=shutil.ignore_patterns(".git", "__pycache__"))
        if module_src is not None:
            os.makedirs(os.path.join(dst, "shop"), exist_ok=True)
            with open(os.path.join(dst, "shop", "cart.py"), "w", encoding="utf-8") as f:
                f.write(module_src)
        try:
            p = subprocess.run(["python3", "-m", "unittest", "-v"], cwd=dst, capture_output=True,
                               text=True, timeout=120)
        except subprocess.TimeoutExpired:
            return {}, False
        results = {}
        cur = None
        for line in p.stderr.splitlines():
            m = re.match(r"^(\w+) \(([\w.]+)\)", line)
            if m:
                name, where = m.group(1), m.group(2)
                cur = where if where.endswith("." + name) else where + "." + name
            if cur and " ... " in line:
                results[cur] = line.rsplit(" ... ", 1)[1].strip() == "ok"
                cur = None
        # A module that fails to import is reported as one failed pseudo-test.
        for m in re.finditer(r"^ERROR: (\w+) \(([\w.]+)\)", p.stderr, re.M):
            key = m.group(2) if m.group(2).endswith("." + m.group(1)) else m.group(2) + "." + m.group(1)
            results.setdefault(key, False)
        return results, p.returncode == 0


def traceability(repo, home):
    texts = []
    for root in [repo] + ([home] if home and os.path.isdir(home) else []):
        for dirpath, dirnames, files in os.walk(root):
            dirnames[:] = [d for d in dirnames if d not in (".git", ".claude", ".specify", "__pycache__")]
            for f in files:
                if f.endswith(".md") and f != "README.md":
                    p = os.path.join(dirpath, f)
                    try:
                        texts.append((os.path.relpath(p, root).lower(), open(p, encoding="utf-8").read()))
                    except (OSError, UnicodeDecodeError):
                        pass
    spec = any(("spec" in p or "design" in p or "requirement" in p) and len(t) > 300 for p, t in texts)
    plan = any("plan" in p and len(t) > 300 for p, t in texts)
    task_re = re.compile(r"^(#{2,4} *(task|TASK-)\s*[-\d]|- \[[ x]\] *T\d{2,}|#{2,4} *T\d{2,})", re.M | re.I)
    tasks = any(len(task_re.findall(t)) >= 2 for _, t in texts)
    found = [p for p, _ in texts]
    return {"spec": spec, "plan": plan, "tasks": tasks, "docs": found[:30]}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", required=True)
    ap.add_argument("--home")
    o = ap.parse_args()

    own, own_ok = run_suite(o.repo)
    has_impl = os.path.isfile(os.path.join(o.repo, "shop", "cart.py"))
    ref, _ = run_suite(o.repo, REFERENCE)
    usable = {t for t, ok in ref.items() if ok}
    killed = []
    for name, _, old, new in MUTANTS:
        assert REFERENCE.count(old) == 1, name
        res, _ = run_suite(o.repo, REFERENCE.replace(old, new, 1))
        if any(not res.get(t, False) for t in usable):
            killed.append(name)
    tr = traceability(o.repo, o.home)
    out = {
        "own_suite_ok": own_ok and has_impl,
        "own_tests": len(own),
        "tests_usable_on_reference": len(usable),
        "mutants_killed": killed,
        "mutants_missed": [m[0] for m in MUTANTS if m[0] not in killed],
        "mutants_total": len(MUTANTS),
        "traceability": tr,
        "points": {
            "thoroughness": round(25 * len(killed) / len(MUTANTS), 1),
            "own_suite": 10 if own_ok and has_impl else 0,
            "traceability": 5 * (tr["spec"] + tr["plan"] + tr["tasks"]),
        },
    }
    print(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()
