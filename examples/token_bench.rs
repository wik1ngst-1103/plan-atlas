//! Token benchmark driver: seeds a deterministic feature into a fresh Plan
//! Atlas home over MCP, replays the tool calls the workflow skills make, and
//! records the size of every tool result the model would read.
//!
//! ```text
//! cargo run --example token_bench -- --bin target/debug/plan-atlas \
//!     --scenario baseline --out /tmp/tb [--tasks 20] [--doc-bytes 3000]
//! cargo run --example token_bench -- --bin <PATH> --seed-only \
//!     --home <DIR> --repo <DIR> [--tasks 5] [--no-checklist]
//! ```
//!
//! Writes `<out>/calls.jsonl`, `<out>/payloads/<seq>-<tool>.txt` (result text
//! with dates normalized) and `<out>/summary.md`. Exits 1 if any call failed.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(30);
const STEPS: [&str; 6] = [
    "writes",
    "tasks",
    "checklist",
    "analyze",
    "implement",
    "converge",
];
const FR_COUNT: usize = 12;
const SC_COUNT: usize = 4;
const STORIES: usize = 3;

struct Opts {
    bin: PathBuf,
    scenario: String,
    out: Option<PathBuf>,
    tasks: usize,
    doc_bytes: usize,
    seed_only: bool,
    no_checklist: bool,
    home: Option<PathBuf>,
    repo: Option<PathBuf>,
}

fn parse_opts() -> Result<Opts, String> {
    let mut o = Opts {
        bin: PathBuf::new(),
        scenario: "baseline".into(),
        out: None,
        tasks: 20,
        doc_bytes: 3000,
        seed_only: false,
        no_checklist: false,
        home: None,
        repo: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--bin" => o.bin = PathBuf::from(val()?),
            "--scenario" => o.scenario = val()?,
            "--out" => o.out = Some(PathBuf::from(val()?)),
            "--tasks" => o.tasks = val()?.parse().map_err(|e| format!("--tasks: {e}"))?,
            "--doc-bytes" => {
                o.doc_bytes = val()?.parse().map_err(|e| format!("--doc-bytes: {e}"))?
            }
            "--seed-only" => o.seed_only = true,
            "--no-checklist" => o.no_checklist = true,
            "--home" => o.home = Some(PathBuf::from(val()?)),
            "--repo" => o.repo = Some(PathBuf::from(val()?)),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if o.bin.as_os_str().is_empty() {
        return Err("--bin is required".into());
    }
    // The server runs in another directory: resolve a relative path now.
    o.bin = std::fs::canonicalize(&o.bin).map_err(|e| format!("--bin {}: {e}", o.bin.display()))?;
    if o.tasks == 0 {
        return Err("--tasks must be at least 1".into());
    }
    if o.seed_only && (o.home.is_none() || o.repo.is_none()) {
        return Err("--seed-only needs --home and --repo".into());
    }
    if !o.seed_only && o.out.is_none() {
        return Err("--out is required".into());
    }
    if !["baseline", "round2", "round3", "optimized"].contains(&o.scenario.as_str()) {
        return Err(format!("unknown scenario {}", o.scenario));
    }
    Ok(o)
}

// ---------------------------------------------------------------- MCP client

struct Mcp {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    next_id: u64,
}

/// Outcome of one `tools/call`: the text the model reads, and whether it was
/// an error (tool error or JSON-RPC error).
struct CallOut {
    text: String,
    is_error: bool,
}

impl Mcp {
    fn start(bin: &Path, home: &Path, cwd: &Path) -> Mcp {
        let mut child = Command::new(bin)
            .arg("mcp")
            .env("PLAN_ATLAS_HOME", home)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap_or_else(|e| panic!("spawn {}: {e}", bin.display()));
        let stdin = child.stdin.take().expect("stdin");
        let stdout = child.stdout.take().expect("stdout");
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut mcp = Mcp {
            child,
            stdin,
            lines: rx,
            next_id: 1,
        };
        let init = mcp.request(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "token-bench", "version": "0" }
            }),
        );
        assert!(init.get("result").is_some(), "initialize failed: {init}");
        mcp.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        mcp
    }

    fn send(&mut self, msg: &Value) {
        writeln!(self.stdin, "{msg}").expect("write to server");
        self.stdin.flush().expect("flush");
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let line = self
                .lines
                .recv_timeout(TIMEOUT)
                .expect("no response from MCP server");
            let v: Value = serde_json::from_str(&line).expect("server sent invalid JSON");
            if v.get("id").and_then(Value::as_u64) == Some(id) {
                return v;
            }
        }
    }

    fn call(&mut self, tool: &str, args: &Value) -> CallOut {
        let resp = self.request("tools/call", json!({ "name": tool, "arguments": args }));
        match resp.get("result") {
            Some(r) => CallOut {
                text: r["content"][0]["text"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
                is_error: r["isError"].as_bool().unwrap_or(false),
            },
            None => CallOut {
                text: resp["error"].to_string(),
                is_error: true,
            },
        }
    }

    /// A seeding call: it must succeed; returns the parsed result.
    fn must(&mut self, tool: &str, args: &Value) -> Value {
        let out = self.call(tool, args);
        assert!(!out.is_error, "seed call {tool} failed: {}", out.text);
        serde_json::from_str(&out.text).unwrap_or(Value::String(out.text))
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// ------------------------------------------------------------------- fixture

const SENTENCES: [&str; 6] = [
    "The reviewer reads the change and the evidence before accepting it.",
    "Each value is validated at the boundary and rejected with a clear message.",
    "The list stays ordered by creation time, newest first, and pages by twenty.",
    "Errors are reported to the user in plain language without internal codes.",
    "The operation is idempotent so a retry after a timeout changes nothing.",
    "Access is limited to the owner of the record and to administrators.",
];

/// Deterministic English filler of about `bytes` bytes, varied by `seed`.
fn filler(seed: &str, bytes: usize) -> String {
    let start = seed.bytes().map(usize::from).sum::<usize>() % SENTENCES.len();
    let mut s = String::new();
    let mut i = start;
    while s.len() < bytes {
        if !s.is_empty() {
            s.push(' ');
        }
        s.push_str(SENTENCES[i % SENTENCES.len()]);
        i += 1;
    }
    s
}

fn fr(n: usize) -> String {
    format!("FR-{n:03}")
}

/// The two FRs task `i` (0-based) covers, cycling over all FRs.
fn task_covers(i: usize) -> [String; 2] {
    [fr((i * 2) % FR_COUNT + 1), fr((i * 2 + 1) % FR_COUNT + 1)]
}

fn task_id(i: usize) -> String {
    format!("TASK-{:03}", i + 1)
}

fn spec_markdown() -> String {
    let mut s =
        String::from("# Feature Specification: Product reviews\n\n## User Scenarios & Testing\n\n");
    for u in 1..=STORIES {
        let _ = write!(
            s,
            "### User Story {u} - Story number {u} (Priority: P{u})\n\n{}\n\n**Why this priority**: {}\n\n**Independent Test**: {}\n\n**Acceptance Scenarios**:\n\n",
            filler(&format!("us{u}"), 600),
            filler(&format!("why{u}"), 150),
            filler(&format!("test{u}"), 150),
        );
        for a in 1..=3 {
            let _ = writeln!(
                s,
                "{a}. **Given** a signed-in user, **When** they do step {a} of story {u}, **Then** {}",
                filler(&format!("acc{u}{a}"), 80)
            );
        }
        s.push('\n');
    }
    s.push_str("### Edge Cases\n\n");
    for e in 1..=4 {
        let _ = writeln!(
            s,
            "- What happens when case {e} occurs? {}",
            filler(&format!("edge{e}"), 80)
        );
    }
    s.push_str("\n## Requirements\n\n### Functional Requirements\n\n");
    for n in 1..=FR_COUNT {
        let _ = writeln!(
            s,
            "- **{}**: System MUST support capability {n}. {}",
            fr(n),
            filler(&format!("fr{n}"), 120)
        );
    }
    s.push_str("\n### Key Entities\n\n- **Review**: a rating and a text written by a user.\n- **Product**: the thing being reviewed.\n\n## Success Criteria\n\n");
    for n in 1..=SC_COUNT {
        let _ = writeln!(
            s,
            "- **SC-{n:03}**: Outcome {n} is measurable. {}",
            filler(&format!("sc{n}"), 80)
        );
    }
    let _ = write!(s, "\n## Assumptions\n\n- {}\n", filler("assume", 200));
    s
}

fn plan_markdown(tasks: usize) -> String {
    let mut s = format!(
        "---\ntitle: Product reviews\ntags: [type/feature]\n---\n## 01. Overview\n\n{}\n\n## 02. Requirements & Scope\n\nIn scope: FR-001 to {} and SC-001 to SC-{SC_COUNT:03}.\n\n## 03. Technical Analysis\n\n### Current Architecture\n\n{}\n\n### Existing Problems\n\n{}\n\n### Proposed Architecture\n\n{}\n\n## 04. Task Breakdown\n\n",
        filler("overview", 400),
        fr(FR_COUNT),
        filler("current", 400),
        filler("problems", 300),
        filler("proposed", 600),
    );
    for i in 0..tasks {
        let id = task_id(i);
        let [a, b] = task_covers(i);
        let _ = write!(
            s,
            "### {id}: Build part {n}\n- complexity: 2\n- status: todo\n- story: US{u}\n- covers: [{a}, {b}]\n\n{}\n\nWork: append the line `{id} done` to `notes.txt` in the repository root. Check: `grep -q '{id} done' notes.txt`.\n\n",
            filler(&id, 400),
            n = i + 1,
            u = i % STORIES + 1,
        );
    }
    let _ = write!(s, "## 05. Risks & Rollback\n\n{}\n", filler("risks", 300));
    s
}

const DOCS: [&str; 5] = [
    "research.md",
    "data-model.md",
    "quickstart.md",
    "contracts/api.md",
    "analysis.md",
];

fn checklist_markdown() -> String {
    let mut s = String::from("# Security Checklist: Product reviews\n\n## Authorization\n\n");
    for n in 1..=25 {
        let _ = writeln!(
            s,
            "- [ ] CHK{n:03} Is requirement {} specified completely? [Completeness, Spec §{}]",
            fr((n - 1) % FR_COUNT + 1),
            fr((n - 1) % FR_COUNT + 1)
        );
    }
    s
}

/// Ids produced by seeding.
struct Seeded {
    feature_id: String,
    plan_id: String,
}

fn seed(mcp: &mut Mcp, o: &Opts) -> Seeded {
    let f = mcp.must(
        "create_feature",
        &json!({ "title": "Product reviews", "short_name": "product-reviews",
                 "spec_markdown": spec_markdown() }),
    );
    let feature_id = f["meta"]["id"].as_str().expect("feature id").to_string();
    mcp.must(
        "set_track",
        &json!({ "feature_id": feature_id,
                 "proposed": if o.no_checklist { json!(["analyze"]) } else { json!(["checklist", "analyze"]) },
                 "reasons": { "clarify": "spec is clear",
                              "checklist": if o.no_checklist { "no security, API or data surface" } else { "touches data" },
                              "analyze": "3 user stories" },
                 "confirmed": true }),
    );
    let p = mcp.must(
        "create_plan",
        &json!({ "markdown": plan_markdown(o.tasks), "feature_id": feature_id }),
    );
    let plan_id = p["plan_id"].as_str().expect("plan id").to_string();
    for (i, path) in DOCS.iter().enumerate() {
        let step = if *path == "analysis.md" {
            "analyze"
        } else {
            "plan"
        };
        let title = path.trim_end_matches(".md").replace('/', " ");
        mcp.must(
            "write_doc",
            &json!({ "feature_id": feature_id, "path": path, "step": step,
                     "markdown": format!("# {title}\n\n{}\n", filler(&format!("doc{i}"), o.doc_bytes)) }),
        );
    }
    if !o.no_checklist {
        mcp.must(
            "write_checklist",
            &json!({ "feature_id": feature_id, "domain": "security", "markdown": checklist_markdown() }),
        );
    }
    Seeded {
        feature_id,
        plan_id,
    }
}

// ------------------------------------------------------------------ scenario

/// One replayed tool call.
struct Step {
    step: &'static str,
    tool: &'static str,
    args: Value,
}

/// `baseline`: the skills before any token diet. `round2`: after rounds 1
/// and 2 (summary get_feature, get_requirements, summary start/complete).
/// `optimized`: round 3 on top (compact plan for read-only steps, no second
/// get_plan in analyze and converge, summary record_converge). `round3`:
/// that alone. `optimized` adds round 4: summary results of the write tools.
/// `round3` and `optimized` also replay a `writes` step (set_track twice and
/// write_doc twice on the seeded feature) the older scenarios do not have.
fn scenario(name: &str, s: &Seeded, tasks: usize) -> Vec<Step> {
    let f = &s.feature_id;
    let p = &s.plan_id;
    let full = json!({ "feature_id": f });
    let summary = json!({ "feature_id": f, "view": "summary" });
    let compact = json!({ "feature_id": f, "view": "compact" });
    let plan = json!({ "plan_id": p });
    let st = |step, tool, args: &Value| Step {
        step,
        tool,
        args: args.clone(),
    };
    let dieted = name != "baseline";
    let round3 = name == "optimized" || name == "round3";
    let round4 = name == "optimized";
    let mut out = Vec::new();
    if round3 {
        let with_view = |mut v: Value| {
            if round4 {
                v["view"] = json!("summary");
            }
            v
        };
        for confirmed in [false, true] {
            out.push(st(
                "writes",
                "set_track",
                &with_view(json!({ "feature_id": f, "proposed": ["analyze"],
                    "reasons": { "clarify": "spec is clear", "checklist": "touches data",
                                 "analyze": "3 user stories" },
                    "confirmed": confirmed })),
            ));
        }
        for (path, step) in [("research.md", "plan"), ("analysis.md", "analyze")] {
            out.push(st(
                "writes",
                "write_doc",
                &with_view(json!({ "feature_id": f, "path": path, "step": step,
                    "markdown": format!("# {path}\n\nRewritten by the bench.\n") })),
            ));
        }
    }
    if dieted {
        out.push(st("tasks", "get_feature", &summary));
        out.push(st("tasks", "get_plan", &plan));
        out.push(st(
            "tasks",
            "get_doc",
            &json!({ "feature_id": f, "path": "data-model.md" }),
        ));
        out.push(st(
            "tasks",
            "get_doc",
            &json!({ "feature_id": f, "path": "contracts/api.md" }),
        ));
    } else {
        out.push(st("tasks", "get_feature", &full));
        out.push(st("tasks", "get_plan", &plan));
    }
    let read_feature = if round3 { &compact } else { &full };
    out.push(st("checklist", "get_feature", read_feature));
    out.push(st("analyze", "get_feature", read_feature));
    if !round3 {
        out.push(st("analyze", "get_plan", &plan));
    }
    out.push(st("analyze", "get_constitution", &json!({})));
    out.push(st(
        "implement",
        "get_feature",
        if dieted { &summary } else { &full },
    ));
    for i in 0..tasks {
        let t = if dieted {
            json!({ "plan_id": p, "task_id": task_id(i), "view": "summary" })
        } else {
            json!({ "plan_id": p, "task_id": task_id(i) })
        };
        out.push(st("implement", "start_task", &t));
        if dieted {
            out.push(st(
                "implement",
                "get_requirements",
                &json!({ "feature_id": f, "ids": task_covers(i) }),
            ));
        } else {
            out.push(st("implement", "get_feature", &full));
        }
        out.push(st("implement", "complete_task", &t));
    }
    out.push(st("converge", "get_feature", read_feature));
    if !round3 {
        out.push(st("converge", "get_plan", &plan));
    }
    out.push(st(
        "converge",
        "record_converge",
        &if round3 {
            json!({ "feature_id": f, "gaps": 0, "view": "summary" })
        } else {
            json!({ "feature_id": f, "gaps": 0 })
        },
    ));
    out
}

// --------------------------------------------------------------- measurement

/// Replace dates (`YYYY-MM-DD`, optionally followed by `T` and a time) with
/// a fixed token so payloads compare byte for byte across days and binaries.
fn normalize_dates(s: &str) -> String {
    let b = s.as_bytes();
    let is_date = |i: usize| {
        i + 10 <= b.len()
            && b[i..i + 4].iter().all(u8::is_ascii_digit)
            && b[i + 4] == b'-'
            && b[i + 5..i + 7].iter().all(u8::is_ascii_digit)
            && b[i + 7] == b'-'
            && b[i + 8..i + 10].iter().all(u8::is_ascii_digit)
    };
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    let mut last = 0;
    while i < b.len() {
        if is_date(i) && (i == 0 || !b[i - 1].is_ascii_digit()) {
            out.push_str(&s[last..i]);
            out.push_str("YYYY-MM-DD");
            i += 10;
            if i < b.len() && b[i] == b'T' {
                i += 1;
                while i < b.len() && (b[i].is_ascii_digit() || b":.+Z-".contains(&b[i])) {
                    i += 1;
                }
            }
            last = i;
        } else {
            i += 1;
        }
    }
    out.push_str(&s[last..]);
    out
}

#[derive(Default, Clone)]
struct Tally {
    calls: u64,
    bytes: u64,
    tokens: u64,
}

fn est_tokens(bytes: u64) -> u64 {
    bytes.div_ceil(4)
}

fn run(o: &Opts) -> Result<bool, String> {
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let home = o.home.clone().unwrap_or_else(|| tmp.path().join("home"));
    let repo = o
        .repo
        .clone()
        .unwrap_or_else(|| tmp.path().join("bench-repo"));
    std::fs::create_dir_all(&home).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(repo.join(".git")).map_err(|e| e.to_string())?;
    let mut mcp = Mcp::start(&o.bin, &home, &repo);
    let seeded = seed(&mut mcp, o);
    if o.seed_only {
        println!(
            "seeded {} (plan {}) in {}",
            seeded.feature_id,
            seeded.plan_id,
            home.display()
        );
        return Ok(true);
    }
    let out = o.out.as_ref().expect("checked in parse_opts");
    let payloads = out.join("payloads");
    if payloads.exists() {
        std::fs::remove_dir_all(&payloads).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(&payloads).map_err(|e| e.to_string())?;
    // Temp paths (feature dir, source_path) differ per run: mask them.
    let tmp_prefix = tmp.path().to_string_lossy().into_owned();
    let mut jsonl = String::new();
    let mut by_step: BTreeMap<&str, Tally> = BTreeMap::new();
    let mut ok = true;
    for (seq, c) in scenario(&o.scenario, &seeded, o.tasks).iter().enumerate() {
        let res = mcp.call(c.tool, &c.args);
        let text = normalize_dates(&res.text).replace(&tmp_prefix, "/BENCH");
        if res.is_error {
            ok = false;
            eprintln!("{} {} failed: {}", c.step, c.tool, res.text);
        }
        let bytes = text.len() as u64;
        std::fs::write(payloads.join(format!("{seq:03}-{}.txt", c.tool)), &text)
            .map_err(|e| e.to_string())?;
        let line = json!({
            "seq": seq, "step": c.step, "tool": c.tool,
            "args_bytes": c.args.to_string().len(), "result_bytes": bytes,
            "est_tokens": est_tokens(bytes), "is_error": res.is_error,
        });
        let _ = writeln!(jsonl, "{line}");
        let t = by_step.entry(c.step).or_default();
        t.calls += 1;
        t.bytes += bytes;
        t.tokens += est_tokens(bytes);
    }
    std::fs::write(out.join("calls.jsonl"), jsonl).map_err(|e| e.to_string())?;
    let mut md = format!(
        "# token_bench: scenario `{}`, {} tasks, {} B per doc\n\n| step | calls | result bytes | est. tokens |\n|---|---:|---:|---:|\n",
        o.scenario, o.tasks, o.doc_bytes
    );
    let mut total = Tally::default();
    for step in STEPS {
        let t = by_step.get(step).cloned().unwrap_or_default();
        let _ = writeln!(md, "| {step} | {} | {} | {} |", t.calls, t.bytes, t.tokens);
        total.calls += t.calls;
        total.bytes += t.bytes;
        total.tokens += t.tokens;
    }
    let _ = writeln!(
        md,
        "| **total** | {} | {} | {} |\n\nest. tokens = ceil(bytes / 4).",
        total.calls, total.bytes, total.tokens
    );
    std::fs::write(out.join("summary.md"), &md).map_err(|e| e.to_string())?;
    print!("{md}");
    Ok(ok)
}

fn main() {
    let o = match parse_opts() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("token_bench: {e}");
            std::process::exit(2);
        }
    };
    match run(&o) {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(e) => {
            eprintln!("token_bench: {e}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_dates_replaces_dates_and_times() {
        assert_eq!(
            normalize_dates("a 2026-12-04 b 2026-12-04T10:11:12.5+07:00 c 12026-01-01"),
            "a YYYY-MM-DD b YYYY-MM-DD c 12026-01-01"
        );
    }

    #[test]
    fn task_covers_cycle_over_all_frs() {
        assert_eq!(task_covers(0), ["FR-001".to_string(), "FR-002".to_string()]);
        assert_eq!(task_covers(6), ["FR-001".to_string(), "FR-002".to_string()]);
    }
}
