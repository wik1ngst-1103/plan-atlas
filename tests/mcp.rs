//! Drives `plan-atlas mcp` over newline-delimited JSON-RPC on stdin/stdout,
//! and `plan-atlas task start|done` as a subprocess.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use plan_atlas::config::Paths;
use plan_atlas::index::Indexer;
use plan_atlas::store::Store;
use plan_atlas::taxonomy::Taxonomy;
use serde_json::{Value, json};
use tempfile::TempDir;

const TIMEOUT: Duration = Duration::from_secs(10);

fn bin() -> PathBuf {
    assert_cmd::cargo::cargo_bin("plan-atlas")
}

struct Env {
    dir: TempDir,
}

impl Env {
    /// Temp dir holding `home/` (PLAN_ATLAS_HOME) and a repo `My Repo/` with
    /// `.git/` and a nested `src/` subdirectory.
    fn new() -> Env {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("home")).unwrap();
        std::fs::create_dir_all(dir.path().join("My Repo/.git")).unwrap();
        std::fs::create_dir_all(dir.path().join("My Repo/src")).unwrap();
        Env { dir }
    }
    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }
    fn repo_src(&self) -> PathBuf {
        self.dir.path().join("My Repo/src")
    }
    fn plans(&self) -> PathBuf {
        self.home().join("plans")
    }
}

struct Mcp {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    next_id: u64,
    /// Responses read while waiting for a different id.
    pending: HashMap<u64, Value>,
    /// The `initialize` result (server info and instructions).
    init: Value,
}

impl Mcp {
    fn start(env: &Env) -> Mcp {
        Mcp::start_in(&env.home(), &env.repo_src())
    }

    /// The server with `home` as PLAN_ATLAS_HOME, run in `cwd`.
    fn start_in(home: &Path, cwd: &Path) -> Mcp {
        let mut child = Command::new(bin())
            .arg("mcp")
            .env("PLAN_ATLAS_HOME", home)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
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
            pending: HashMap::new(),
            init: Value::Null,
        };
        let init = mcp.request(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "0" }
            }),
        );
        assert!(init.get("result").is_some(), "initialize failed: {init}");
        mcp.init = init["result"].clone();
        mcp.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        mcp
    }

    fn send(&mut self, msg: Value) {
        writeln!(self.stdin, "{msg}").unwrap();
        self.stdin.flush().unwrap();
    }

    /// Send a request without waiting; returns its id.
    fn send_request(&mut self, method: &str, params: Value) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        id
    }

    /// Wait for the response with this id.
    fn wait(&mut self, id: u64) -> Value {
        if let Some(v) = self.pending.remove(&id) {
            return v;
        }
        loop {
            let line = self
                .lines
                .recv_timeout(TIMEOUT)
                .expect("no response from MCP server");
            let v: Value = serde_json::from_str(&line).unwrap();
            match v.get("id").and_then(Value::as_u64) {
                Some(got) if got == id => return v,
                Some(got) => {
                    self.pending.insert(got, v);
                }
                None => {}
            }
        }
    }

    /// Send a request and wait for the response with the same id.
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.send_request(method, params);
        self.wait(id)
    }

    /// `tools/call`; returns (is_error, parsed JSON of the first text content
    /// or the raw text if it is not JSON).
    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let resp = self.request("tools/call", json!({ "name": name, "arguments": args }));
        let result = resp
            .get("result")
            .unwrap_or_else(|| panic!("tools/call {name} failed: {resp}"));
        let is_error = result["isError"].as_bool().unwrap_or(false);
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        let body = serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_string()));
        (is_error, body)
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

const FULL_PLAN: &str = "---
title: Migrate sessions to JWT
tags: [type/feature]
owner: alice
---
## 01. Overview

Move sessions to JWT.

## 02. Requirements & Scope

Scope.

## 03. Technical Analysis

Analysis.

## 04. Task Breakdown

### TASK-001: Authentication Service
- complexity: 3
- status: todo

Build it.

## 05. Risks & Rollback

Rollback.
";

const MISSING_SECTION_PLAN: &str = "---
title: Half a plan
---
## 01. Overview

Text.

## 04. Task Breakdown

### TASK-001: Only task
- status: todo
";

fn md_files(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    out.retain(|p| p.extension().is_some_and(|e| e == "md"));
    out.sort();
    out
}

#[test]
fn tools_list_has_all_tools() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let resp = mcp.request("tools/list", json!({}));
    let mut names: Vec<String> = resp["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "complete_task",
            "create_feature",
            "create_plan",
            "get_constitution",
            "get_doc",
            "get_feature",
            "get_plan",
            "get_requirements",
            "get_taxonomy",
            "list_features",
            "list_plans",
            "record_converge",
            "resume",
            "search_plans",
            "set_track",
            "start_task",
            "update_constitution",
            "update_plan",
            "update_spec",
            "write_checklist",
            "write_doc",
        ]
    );
    for t in resp["result"]["tools"].as_array().unwrap() {
        assert!(
            t["description"].as_str().is_some_and(|d| d.len() > 20),
            "tool {} needs a description",
            t["name"]
        );
        let read_only = [
            "list_plans",
            "search_plans",
            "get_plan",
            "get_taxonomy",
            "get_feature",
            "get_doc",
            "get_requirements",
            "list_features",
            "get_constitution",
            "resume",
        ]
        .contains(&t["name"].as_str().unwrap());
        let hint = t["annotations"]["readOnlyHint"].as_bool();
        if read_only {
            assert_eq!(hint, Some(true), "{} should be read-only", t["name"]);
        } else {
            assert_ne!(hint, Some(true), "{} writes", t["name"]);
        }
    }
}

#[test]
fn create_plan_writes_file_with_assigned_id() {
    let env = Env::new();
    let fix = fix_target(&env);
    let mut mcp = Mcp::start(&env);
    let (err, out) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fix] }),
    );
    assert!(!err, "{out}");
    assert_eq!(out["plan_id"], "PLAN-my-repo-001");
    assert_eq!(out["warnings"], json!([]));

    let files = md_files(&env.plans().join("my-repo"));
    assert_eq!(files.len(), 1, "{files:?}");
    let name = files[0].file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.ends_with("-migrate-sessions-to-jwt.md"), "{name}");
    assert_eq!(Path::new(out["path"].as_str().unwrap()), files[0]);

    let text = std::fs::read_to_string(&files[0]).unwrap();
    assert!(text.contains("id: PLAN-my-repo-001\n"), "{text}");
    assert!(text.contains("project: my-repo\n"), "{text}");
    assert!(text.contains("owner: alice\n"), "{text}");
    let created = name[..10].to_string();
    assert!(text.contains(&format!("created: {created}\n")), "{text}");
    // Body is kept byte-for-byte.
    let body = FULL_PLAN.split_once("---\n## 01.").unwrap().1;
    assert!(text.ends_with(body), "{text}");

    // The plan is indexed and readable through get_plan.
    let (err, plan) = mcp.call("get_plan", json!({ "plan_id": "PLAN-my-repo-001" }));
    assert!(!err, "{plan}");
    assert_eq!(plan["title"], "Migrate sessions to JWT");
    assert_eq!(plan["tasks"][0]["id"], "TASK-001");

    // A second plan with the same title gets the next id and a distinct file.
    let (_, out2) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fix] }),
    );
    assert_eq!(out2["plan_id"], "PLAN-my-repo-002");
    let files = md_files(&env.plans().join("my-repo"));
    assert_eq!(files.len(), 2, "{files:?}");
    assert!(out2["path"].as_str().unwrap().ends_with("-jwt-2.md"));
}

#[test]
fn create_plan_without_frontmatter_gets_one() {
    let env = Env::new();
    let fix = fix_target(&env);
    let mut mcp = Mcp::start(&env);
    let md = "# Quick idea\n\nJust notes.\n";
    let (err, out) = mcp.call("create_plan", json!({ "markdown": md, "fixes": [fix] }));
    assert!(!err, "{out}");
    let text = std::fs::read_to_string(out["path"].as_str().unwrap()).unwrap();
    assert!(text.starts_with("---\n"), "{text}");
    assert!(text.contains("id: PLAN-my-repo-001\n"), "{text}");
    assert!(text.contains("title: Quick idea\n"), "{text}");
    assert!(
        text.ends_with("---\n# Quick idea\n\nJust notes.\n"),
        "{text}"
    );
}

#[test]
fn create_plan_returns_warnings_for_missing_section() {
    let env = Env::new();
    let fix = fix_target(&env);
    let mut mcp = Mcp::start(&env);
    let (err, out) = mcp.call(
        "create_plan",
        json!({ "markdown": MISSING_SECTION_PLAN, "fixes": [fix] }),
    );
    assert!(!err, "{out}");
    let codes: Vec<&str> = out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["code"].as_str().unwrap())
        .collect();
    assert_eq!(codes.iter().filter(|c| **c == "missing_section").count(), 3);
    // The plan is still written.
    assert!(Path::new(out["path"].as_str().unwrap()).is_file());
}

#[test]
fn project_name_sanitized() {
    let env = Env::new();
    let x_fix = format!("{}/FR-001", feature_in(&env, "x", "Target").0);
    let mut mcp = Mcp::start(&env);
    let (err, out) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "project": "../x", "fixes": [x_fix] }),
    );
    assert!(!err, "{out}");
    assert_eq!(out["plan_id"], "PLAN-x-001");
    assert_eq!(md_files(&env.plans().join("x")).len(), 1);
    assert!(!env.home().join("x").exists());
    assert!(!env.dir.path().join("x").exists());
}

#[test]
fn start_task_sets_in_progress() {
    let env = Env::new();
    let fix = fix_target(&env);
    let mut mcp = Mcp::start(&env);
    let (_, created) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fix] }),
    );
    let path = PathBuf::from(created["path"].as_str().unwrap());

    let (err, plan) = mcp.call(
        "start_task",
        json!({ "plan_id": "PLAN-my-repo-001", "task_id": "TASK-001" }),
    );
    assert!(!err, "{plan}");
    assert_eq!(plan["tasks"][0]["status"], "in_progress");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("- status: in_progress\n"), "{text}");

    let (err, plan) = mcp.call(
        "complete_task",
        json!({ "plan_id": "PLAN-my-repo-001", "task_id": "TASK-001" }),
    );
    assert!(!err, "{plan}");
    assert_eq!(plan["plan"]["tasks"][0]["status"], "done");
}

#[test]
fn unknown_plan_or_task_is_a_tool_error() {
    let env = Env::new();
    let fix = fix_target(&env);
    let mut mcp = Mcp::start(&env);
    let (err, msg) = mcp.call(
        "start_task",
        json!({ "plan_id": "PLAN-nope-001", "task_id": "TASK-001" }),
    );
    assert!(err);
    assert!(msg.as_str().unwrap().contains("PLAN-nope-001"), "{msg}");

    mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fix] }),
    );
    let (err, msg) = mcp.call(
        "complete_task",
        json!({ "plan_id": "PLAN-my-repo-001", "task_id": "TASK-999" }),
    );
    assert!(err);
    assert!(msg.as_str().unwrap().contains("TASK-999"), "{msg}");

    let (err, _) = mcp.call("get_plan", json!({ "plan_id": "PLAN-nope-001" }));
    assert!(err);
    let (err, _) = mcp.call(
        "update_plan",
        json!({ "plan_id": "PLAN-nope-001", "markdown": FULL_PLAN }),
    );
    assert!(err);
}

#[test]
fn update_plan_keeps_id_project_created_and_path() {
    let env = Env::new();
    let fix = fix_target(&env);
    let mut mcp = Mcp::start(&env);
    let (_, created) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fix] }),
    );
    let path = created["path"].as_str().unwrap().to_string();
    let before = std::fs::read_to_string(&path).unwrap();

    let edited = FULL_PLAN
        .replace(
            "title: Migrate sessions to JWT",
            "title: JWT v2\nid: PLAN-evil-009\nproject: evil",
        )
        .replace("## 05. Risks & Rollback\n\nRollback.\n", "");
    let (err, out) = mcp.call(
        "update_plan",
        json!({ "plan_id": "PLAN-my-repo-001", "markdown": edited }),
    );
    assert!(!err, "{out}");
    assert_eq!(out["plan_id"], "PLAN-my-repo-001");
    assert_eq!(out["path"].as_str().unwrap(), path);
    assert!(
        out["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "missing_section")
    );

    let after = std::fs::read_to_string(&path).unwrap();
    assert_ne!(before, after);
    assert!(after.contains("id: PLAN-my-repo-001\n"), "{after}");
    assert!(after.contains("project: my-repo\n"), "{after}");
    assert!(after.contains("title: JWT v2\n"), "{after}");
    assert!(!after.contains("evil"), "{after}");
    let created_line = before.lines().find(|l| l.starts_with("created: ")).unwrap();
    assert!(after.contains(created_line), "{after}");

    let (_, plan) = mcp.call("get_plan", json!({ "plan_id": "PLAN-my-repo-001" }));
    assert_eq!(plan["title"], "JWT v2");
}

#[test]
fn update_plan_keeps_feature_key() {
    let env = Env::new();
    let (feature_id, dir) = create_feature(&env, "Product reviews");
    let mut mcp = Mcp::start(&env);
    let (_, out) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "feature_id": feature_id }),
    );
    let plan_id = out["plan_id"].as_str().unwrap().to_string();
    let (err, out) = mcp.call(
        "update_plan",
        json!({ "plan_id": plan_id, "markdown": FULL_PLAN.replace("JWT", "JWT2") }),
    );
    assert!(!err, "{out}");
    let text = std::fs::read_to_string(dir.join("plan.md")).unwrap();
    assert!(text.contains("feature: 001-product-reviews\n"), "{text}");
    let (_, plan) = mcp.call("get_plan", json!({ "plan_id": plan_id }));
    assert_eq!(plan["feature"], "001-product-reviews");
}

#[test]
fn feature_flow_over_mcp() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let (err, f) = mcp.call(
        "create_feature",
        json!({ "title": "Product reviews", "spec_markdown": "# Feature Specification: Reviews\n\nText.\n" }),
    );
    assert!(!err, "{f}");
    let id = f["meta"]["id"].as_str().unwrap().to_string();
    assert_eq!(id, "FEAT-my-repo-001");

    let (err, f) = mcp.call(
        "set_track",
        json!({ "feature_id": id, "proposed": ["checklist"],
                "reasons": { "checklist": "touches the UI" }, "confirmed": true }),
    );
    assert!(!err, "{f}");
    assert_eq!(f["meta"]["track"]["confirmed"], true);

    let (err, p) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "feature_id": id }),
    );
    assert!(!err, "{p}");

    let (err, f) = mcp.call(
        "write_checklist",
        json!({ "feature_id": id, "domain": "ui",
                "markdown": "# UI checklist\n\n- [ ] CHK001 Is the empty state specified?\n" }),
    );
    assert!(!err, "{f}");

    let (err, out) = mcp.call("get_feature", json!({ "feature_id": id }));
    assert!(!err, "{out}");
    // Tasks are done, so the current step moves on to implement; the open
    // checklist is flagged on its own step instead.
    assert_eq!(out["feature"]["derived"]["current"], "implement");
    assert_eq!(out["feature"]["derived"]["gate_open"], false);
    assert_eq!(out["feature"]["plan_id"], p["plan_id"]);
    assert_eq!(out["plan"]["id"], p["plan_id"]);
    let ui = out["feature"]["checklists"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["domain"] == "ui")
        .unwrap();
    assert_eq!(ui["items"].as_array().unwrap().len(), 1);

    let (err, list) = mcp.call("list_features", json!({}));
    assert!(!err, "{list}");
    assert_eq!(list[0]["id"], id);

    let (err, f) = mcp.call(
        "write_doc",
        json!({ "feature_id": id, "path": "research.md", "markdown": "# R\n" }),
    );
    assert!(!err, "{f}");
    let (err, f) = mcp.call(
        "write_doc",
        json!({ "feature_id": id, "path": "../x.md", "markdown": "x" }),
    );
    assert!(err, "{f}");

    let (err, f) = mcp.call(
        "update_spec",
        json!({ "feature_id": id, "spec_markdown": "# New\n", "reason": "rewrite" }),
    );
    assert!(!err, "{f}");
    let (err, f) = mcp.call("record_converge", json!({ "feature_id": id, "gaps": 0 }));
    assert!(!err, "{f}");
    assert_eq!(f["meta"]["status"], "converged");

    let (err, c) = mcp.call("get_constitution", json!({}));
    assert!(!err, "{c}");
    assert!(c.is_null() || c == "", "{c}");
    let (err, c) = mcp.call("update_constitution", json!({ "markdown": "# Rules\n" }));
    assert!(!err, "{c}");
    let (_, c) = mcp.call("get_constitution", json!({}));
    assert_eq!(c, "# Rules\n");
}

#[test]
fn list_search_and_taxonomy() {
    let env = Env::new();
    let fix = fix_target(&env);
    let other_fix = format!("{}/FR-001", feature_in(&env, "other", "Target").0);
    let mut mcp = Mcp::start(&env);
    mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fix] }),
    );
    mcp.call(
        "create_plan",
        json!({ "markdown": MISSING_SECTION_PLAN, "project": "other", "fixes": [other_fix] }),
    );

    let (err, all) = mcp.call("list_plans", json!({}));
    assert!(!err, "{all}");
    assert_eq!(all.as_array().unwrap().len(), 2);
    let (_, mine) = mcp.call("list_plans", json!({ "project": "my-repo" }));
    assert_eq!(mine.as_array().unwrap().len(), 1);
    assert_eq!(mine[0]["id"], "PLAN-my-repo-001");

    let (err, found) = mcp.call("search_plans", json!({ "query": "JWT" }));
    assert!(!err, "{found}");
    assert_eq!(found["plans"][0]["id"], "PLAN-my-repo-001");
    let (_, none) = mcp.call(
        "search_plans",
        json!({ "query": "JWT", "tags": ["domain/security"] }),
    );
    assert_eq!(none["plans"], json!([]));
    let (_, tagged) = mcp.call(
        "search_plans",
        json!({ "query": "JWT", "tags": ["type/feature"] }),
    );
    assert_eq!(tagged["plans"][0]["id"], "PLAN-my-repo-001");
    // The untagged task inherits its plan's type/feature topic.
    let (_, task_hit) = mcp.call(
        "search_plans",
        json!({ "query": "Authentication", "tags": ["type/feature"] }),
    );
    assert_eq!(task_hit["tasks"][0]["task"]["id"], "TASK-001", "{task_hit}");

    let (err, tax) = mcp.call("get_taxonomy", json!({}));
    assert!(!err, "{tax}");
    let tags = tax["tags"].as_array().unwrap();
    let feature = tags.iter().find(|t| t["tag"] == "type/feature").unwrap();
    assert!(feature["group"].as_str().is_some_and(|g| !g.is_empty()));
    assert!(feature["label_en"].as_str().is_some_and(|l| !l.is_empty()));
    assert!(feature["desc_en"].is_string());
}

/// `create_plan` results (plan_id, path) for already-sent request ids.
fn collect_created(mcp: &mut Mcp, ids: &[u64]) -> Vec<(String, PathBuf)> {
    ids.iter()
        .map(|&id| {
            let resp = mcp.wait(id);
            let result = &resp["result"];
            assert_ne!(result["isError"], json!(true), "{resp}");
            let out: Value =
                serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
            (
                out["plan_id"].as_str().unwrap().to_string(),
                PathBuf::from(out["path"].as_str().unwrap()),
            )
        })
        .collect()
}

fn send_creates(mcp: &mut Mcp, n: usize, fix: &str) -> Vec<u64> {
    (0..n)
        .map(|_| {
            mcp.send_request(
                "tools/call",
                json!({ "name": "create_plan", "arguments": { "markdown": FULL_PLAN, "fixes": [fix] } }),
            )
        })
        .collect()
}

fn assert_unique(created: &[(String, PathBuf)]) {
    let ids: HashSet<&String> = created.iter().map(|(id, _)| id).collect();
    let paths: HashSet<&PathBuf> = created.iter().map(|(_, p)| p).collect();
    assert_eq!(ids.len(), created.len(), "{created:?}");
    assert_eq!(paths.len(), created.len(), "{created:?}");
    for (id, path) in created {
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.contains(&format!("id: {id}\n")), "{text}");
    }
}

#[test]
fn parallel_create_plan_assigns_unique_ids() {
    let env = Env::new();
    let fix = fix_target(&env);
    let mut mcp = Mcp::start(&env);
    let ids = send_creates(&mut mcp, 8, &fix);
    let created = collect_created(&mut mcp, &ids);
    assert_unique(&created);
    assert_eq!(md_files(&env.plans().join("my-repo")).len(), 8);
}

#[test]
fn two_mcp_processes_assign_unique_ids() {
    let env = Env::new();
    let fix = fix_target(&env);
    let mut a = Mcp::start(&env);
    let mut b = Mcp::start(&env);
    let ids_a = send_creates(&mut a, 6, &fix);
    let ids_b = send_creates(&mut b, 6, &fix);
    let mut created = collect_created(&mut a, &ids_a);
    created.extend(collect_created(&mut b, &ids_b));
    assert_unique(&created);
    assert_eq!(md_files(&env.plans().join("my-repo")).len(), 12);
}

/// A home with the structured fixture indexed in-process.
fn indexed_home() -> (TempDir, Paths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(dir.path().to_path_buf());
    paths.ensure().unwrap();
    let proj = paths.plans.join("auth-gateway");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plans/structured.md"),
        proj.join("2026-11-20-jwt.md"),
    )
    .unwrap();
    let tax = Arc::new(Taxonomy::embedded_default());
    let store = Arc::new(Store::open(&paths.db, tax.clone()).unwrap());
    Indexer::new(paths.clone(), store, tax).full_scan().unwrap();
    (dir, paths)
}

#[test]
fn task_cli_start_and_done() {
    let (_dir, paths) = indexed_home();
    let file = paths.plans.join("auth-gateway/2026-11-20-jwt.md");

    assert_cmd::Command::new(bin())
        .args(["task", "start", "PLAN-auth-gateway-001", "TASK-003"])
        .env("PLAN_ATLAS_HOME", &paths.home)
        .assert()
        .success()
        .stdout("TASK-003 → in_progress\n");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("### TASK-003: RBAC middleware\n- status: in_progress\n"),
        "{text}"
    );

    assert_cmd::Command::new(bin())
        .args(["task", "done", "PLAN-auth-gateway-001", "TASK-003"])
        .env("PLAN_ATLAS_HOME", &paths.home)
        .assert()
        .success()
        .stdout("TASK-003 → done (claimed)\n");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("- status: done\n"), "{text}");
}

#[test]
fn task_cli_unknown_task_fails() {
    let (_dir, paths) = indexed_home();
    assert_cmd::Command::new(bin())
        .args(["task", "start", "PLAN-auth-gateway-001", "TASK-404"])
        .env("PLAN_ATLAS_HOME", &paths.home)
        .assert()
        .failure()
        .code(1)
        .stdout("")
        .stderr(predicates::str::contains("TASK-404"));
}

/// Create a feature in project `my-repo` in-process (same database as the
/// MCP server under test); returns (feature id, feature dir).
fn create_feature(env: &Env, title: &str) -> (String, PathBuf) {
    let paths = Paths::from_home(env.home());
    paths.ensure().unwrap();
    let tax = Taxonomy::embedded_default();
    let store = Store::open(&paths.db, Arc::new(tax.clone())).unwrap();
    let f = plan_atlas::feature::ops::create_feature_op(
        &store,
        &tax,
        &paths,
        "my-repo",
        title,
        None,
        "# Feature Specification: X\n",
        None,
        plan_atlas::feature::FeatureKind::Feature,
        "2026-12-02",
    )
    .unwrap();
    (f.meta.id, f.dir)
}

#[test]
fn create_plan_in_feature_once() {
    let env = Env::new();
    let (feature_id, dir) = create_feature(&env, "Product reviews");
    let mut mcp = Mcp::start(&env);
    let (err, out) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "feature_id": feature_id }),
    );
    assert!(!err, "{out}");
    assert_eq!(out["plan_id"], "PLAN-my-repo-001");
    let plan_path = dir.join("plan.md");
    assert_eq!(Path::new(out["path"].as_str().unwrap()), plan_path);
    let text = std::fs::read_to_string(&plan_path).unwrap();
    assert!(text.contains("feature: 001-product-reviews\n"), "{text}");
    assert!(text.contains("id: PLAN-my-repo-001\n"), "{text}");
    let spec = std::fs::read_to_string(dir.join("spec.md")).unwrap();
    assert!(spec.contains("status: active\n"), "{spec}");
    // No flat plan file was written.
    assert!(md_files(&env.plans().join("my-repo")).is_empty());
    let (_, plan) = mcp.call("get_plan", json!({ "plan_id": "PLAN-my-repo-001" }));
    assert_eq!(plan["feature"], "001-product-reviews");

    let (err, out) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "feature_id": feature_id }),
    );
    assert!(err, "{out}");
    assert_eq!(out, "feature already has a plan; use update_plan");

    let (err, out) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "feature_id": "FEAT-my-repo-404" }),
    );
    assert!(err, "{out}");
}

#[test]
fn plan_id_continues_project_counter_across_flat_and_feature_plans() {
    let env = Env::new();
    let (feature_id, _) = create_feature(&env, "Reviews");
    let (_, other_dir) = create_feature(&env, "Wishlist");
    let fix = fix_target(&env);
    let mut mcp = Mcp::start(&env);
    let (_, flat) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fix] }),
    );
    assert_eq!(flat["plan_id"], "PLAN-my-repo-001");
    let (_, feat) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "feature_id": feature_id }),
    );
    assert_eq!(feat["plan_id"], "PLAN-my-repo-002");
    // A feature plan.md not indexed yet still counts.
    std::fs::write(
        other_dir.join("plan.md"),
        "---\nid: PLAN-my-repo-007\ntitle: Hand written\n---\n# Hand written\n",
    )
    .unwrap();
    let (_, next) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fix] }),
    );
    assert_eq!(next["plan_id"], "PLAN-my-repo-008");
}

// --- evidence on complete_task and update_plan (spec §7.3, §4.2) ---

fn atlas(env: &Env) -> (Paths, Store) {
    let paths = Paths::from_home(env.home());
    paths.ensure().unwrap();
    let store = Store::open(&paths.db, Arc::new(Taxonomy::embedded_default())).unwrap();
    (paths, store)
}

/// What the hook records when a linked session ran `cmd`.
fn ran(store: &Store, session: &str, cmd: &str, ok: bool) {
    use plan_atlas::store::{EventKind, HookEvent, now_ms};
    let stored = store
        .insert_post_tool(&HookEvent {
            at: now_ms(),
            session_id: session.into(),
            agent_id: "main".into(),
            role: "main".into(),
            kind: EventKind::PostTool,
            tool: None,
            step: None,
            ok: Some(ok),
            cmd_hash: Some(plan_atlas::evidence::verify::cmd_hash(cmd)),
        })
        .unwrap();
    assert!(stored);
}

fn current_completion(env: &Env, plan_id: &str) -> plan_atlas::evidence::Completion {
    let file = env
        .plans()
        .join("my-repo/evidence")
        .join(format!("{plan_id}.jsonl"));
    plan_atlas::evidence::read_completions(&file).0["TASK-001"].clone()
}

const PID: &str = "PLAN-my-repo-001";

fn started(env: &Env, mcp: &mut Mcp) -> Store {
    let fix = fix_target(env);
    mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fix] }),
    );
    let (err, _) = mcp.call(
        "start_task",
        json!({ "plan_id": PID, "task_id": "TASK-001" }),
    );
    assert!(!err);
    let (_, store) = atlas(env);
    store.set_session_task("s1", PID, "TASK-001").unwrap();
    store
}

#[test]
fn complete_task_accepts_evidence_and_reports_level() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let store = started(&env, &mut mcp);
    ran(&store, "s1", "cargo test", true);
    let (err, out) = mcp.call(
        "complete_task",
        json!({ "plan_id": PID, "task_id": "TASK-001",
                "evidence": { "commits": ["deadbeef"], "checks": ["cargo test"], "note": "done" } }),
    );
    assert!(!err, "{out}");
    assert_eq!(out["level"], "verified");
    assert_eq!(out["plan"]["tasks"][0]["status"], "done");
    assert!(out["hints"].is_array());
    let c = current_completion(&env, PID);
    assert_eq!(c.via, plan_atlas::evidence::Via::Mcp);
    assert_eq!(c.commits[0].sha, "deadbeef");
    assert!(!c.commits[0].verified);
    assert_eq!(c.checks[0].command, "cargo test");
    assert_eq!(c.note.as_deref(), Some("done"));
}

#[test]
fn complete_task_without_evidence_still_works() {
    let env = Env::new();
    let fix = fix_target(&env);
    let mut mcp = Mcp::start(&env);
    mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fix] }),
    );
    let (err, out) = mcp.call(
        "complete_task",
        json!({ "plan_id": PID, "task_id": "TASK-001" }),
    );
    assert!(!err, "{out}");
    assert_eq!(out["level"], "claimed");
    assert_eq!(out["plan"]["tasks"][0]["status"], "done");
}

#[test]
fn complete_task_refusal_is_a_tool_error() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let store = started(&env, &mut mcp);
    ran(&store, "s1", "cargo test --lib", false);
    let (err, out) = mcp.call(
        "complete_task",
        json!({ "plan_id": PID, "task_id": "TASK-001",
                "evidence": { "checks": ["cargo test --lib"] } }),
    );
    assert!(err, "{out}");
    assert!(out.as_str().unwrap().contains("cargo test --lib"), "{out}");
    let (_, plan) = mcp.call("get_plan", json!({ "plan_id": PID }));
    assert_eq!(plan["tasks"][0]["status"], "in_progress");
}

#[test]
fn update_plan_marking_done_writes_plan_completion() {
    let env = Env::new();
    let fix = fix_target(&env);
    let mut mcp = Mcp::start(&env);
    mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fix] }),
    );
    let done = FULL_PLAN.replace("- status: todo", "- status: done");
    let (err, out) = mcp.call("update_plan", json!({ "plan_id": PID, "markdown": done }));
    assert!(!err, "{out}");
    let c = current_completion(&env, PID);
    assert_eq!(c.via, plan_atlas::evidence::Via::Plan);
    assert!(c.commits.is_empty() && c.checks.is_empty());
    // Writing the same status again records nothing new.
    mcp.call("update_plan", json!({ "plan_id": PID, "markdown": done }));
    let file = env.plans().join("my-repo/evidence/PLAN-my-repo-001.jsonl");
    assert_eq!(std::fs::read_to_string(file).unwrap().lines().count(), 1);
}

#[test]
fn update_plan_cannot_carry_old_evidence_over() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let store = started(&env, &mut mcp);
    ran(&store, "s1", "cargo test", true);
    let (_, out) = mcp.call(
        "complete_task",
        json!({ "plan_id": PID, "task_id": "TASK-001", "evidence": { "checks": ["cargo test"] } }),
    );
    assert_eq!(out["level"], "verified");
    mcp.call(
        "update_plan",
        json!({ "plan_id": PID, "markdown": FULL_PLAN }),
    );
    let done = FULL_PLAN.replace("- status: todo", "- status: done");
    mcp.call("update_plan", json!({ "plan_id": PID, "markdown": done }));
    let c = current_completion(&env, PID);
    assert_eq!(c.via, plan_atlas::evidence::Via::Plan);
    assert_eq!(
        plan_atlas::evidence::task_level(Some(&c)),
        plan_atlas::evidence::TaskLevel::Claimed
    );
}

#[test]
fn tool_list_has_21_tools_including_resume() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let resp = mcp.request("tools/list", json!({}));
    let tools = resp["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 21);
    let resume = tools.iter().find(|t| t["name"] == "resume").unwrap();
    let desc = resume["description"].as_str().unwrap();
    assert!(desc.contains("continue"), "{desc}");
    let props = &resume["inputSchema"]["properties"];
    assert!(
        props["id"].is_object() && props["project"].is_object(),
        "{resume}"
    );
    let complete = tools.iter().find(|t| t["name"] == "complete_task").unwrap();
    let desc = complete["description"].as_str().unwrap();
    assert!(desc.contains("evidence"), "{desc}");
    assert!(
        complete["inputSchema"]["properties"]["evidence"].is_object(),
        "{complete}"
    );
}

#[test]
fn record_converge_lists_open_requirements() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let (err, f) = mcp.call(
        "create_feature",
        json!({ "title": "Product reviews", "spec_markdown":
            "# Feature Specification: Reviews\n\n## Requirements\n- **FR-001**: Post a review.\n- **FR-002**: Reply to a review.\n" }),
    );
    assert!(!err, "{f}");
    let id = f["meta"]["id"].as_str().unwrap().to_string();
    let plan = FULL_PLAN.replace("- status: todo\n", "- status: todo\n- covers: FR-001\n");
    let (err, p) = mcp.call("create_plan", json!({ "markdown": plan, "feature_id": id }));
    assert!(!err, "{p}");

    let (err, out) = mcp.call("record_converge", json!({ "feature_id": id, "gaps": 0 }));
    assert!(!err, "{out}");
    assert_eq!(out["meta"]["status"], "active");
    assert_eq!(out["unverified"], 2);
    let open = out["open_requirements"].as_array().unwrap();
    assert_eq!(open.len(), 2);
    assert_eq!(open[0]["id"], "FR-001");
    assert_eq!(open[0]["state"], "planned");
    assert_eq!(open[0]["tasks"], json!(["TASK-001"]));
    assert_eq!(open[1]["id"], "FR-002");
    assert_eq!(open[1]["state"], "uncovered");
    for r in open {
        assert!(r["next"].as_str().is_some_and(|n| n.len() > 10), "{r}");
    }
    assert_eq!(out["meta"]["converge"][0]["unverified"], 2);
}

/// A claimed requirement's next step reopens the task first: its session link
/// was removed when it was done, so a check run now would not be observed.
#[test]
fn record_converge_next_step_reopens_claimed_tasks() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let (err, f) = mcp.call(
        "create_feature",
        json!({ "title": "Product reviews", "spec_markdown":
            "# Feature Specification: Reviews\n\n## Requirements\n- **FR-001**: Post a review.\n" }),
    );
    assert!(!err, "{f}");
    let id = f["meta"]["id"].as_str().unwrap().to_string();
    let plan = FULL_PLAN.replace("- status: todo\n", "- status: todo\n- covers: FR-001\n");
    let (err, p) = mcp.call("create_plan", json!({ "markdown": plan, "feature_id": id }));
    assert!(!err, "{p}");
    let pid = p["plan_id"].as_str().unwrap().to_string();
    let (err, out) = mcp.call(
        "complete_task",
        json!({ "plan_id": pid, "task_id": "TASK-001" }),
    );
    assert!(!err, "{out}");
    let (err, out) = mcp.call("record_converge", json!({ "feature_id": id, "gaps": 0 }));
    assert!(!err, "{out}");
    let open = out["open_requirements"].as_array().unwrap();
    assert_eq!(open[0]["state"], "claimed");
    let next = open[0]["next"].as_str().unwrap();
    assert!(next.contains("start_task"), "{next}");
}

/// Evidence outlives a deleted plan: create_plan never hands out an id that
/// still has an evidence file, in the project or in a feature folder.
#[test]
fn create_plan_never_reuses_an_id_that_has_evidence() {
    let env = Env::new();
    let fix = fix_target(&env);
    let project = env.plans().join("my-repo");
    std::fs::create_dir_all(project.join("evidence")).unwrap();
    std::fs::write(project.join("evidence/PLAN-my-repo-001.jsonl"), "").unwrap();
    std::fs::create_dir_all(project.join("002-old/evidence")).unwrap();
    std::fs::write(project.join("002-old/evidence/PLAN-my-repo-002.jsonl"), "").unwrap();
    let mut mcp = Mcp::start(&env);
    let (err, out) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fix] }),
    );
    assert!(!err, "{out}");
    assert_eq!(out["plan_id"], "PLAN-my-repo-003");
}

// --- spec lineage: every new plan links to a spec (spec-lineage §3, §5) ---

const SPEC_WITH_REQS: &str = "# Feature Specification: X

## Requirements
- **FR-001**: Shoppers can post a review.
- **FR-002**: Reviews are at most 2000 characters.
";

/// A feature of `project` with FR-001 and FR-002, created in-process.
fn feature_in(env: &Env, project: &str, title: &str) -> (String, PathBuf) {
    let paths = Paths::from_home(env.home());
    paths.ensure().unwrap();
    let tax = Taxonomy::embedded_default();
    let store = Store::open(&paths.db, Arc::new(tax.clone())).unwrap();
    let f = plan_atlas::feature::ops::create_feature_op(
        &store,
        &tax,
        &paths,
        project,
        title,
        None,
        SPEC_WITH_REQS,
        None,
        plan_atlas::feature::FeatureKind::Feature,
        "2026-12-02",
    )
    .unwrap();
    (f.meta.id, f.dir)
}

/// A requirement of a feature in `my-repo` for flat plans to fix: create_plan
/// refuses plans without a link to a spec.
fn fix_target(env: &Env) -> String {
    let (id, _) = feature_in(env, "my-repo", "Fix target");
    format!("{id}/FR-001")
}

#[test]
fn create_plan_without_any_link_is_refused() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    for args in [
        json!({ "markdown": FULL_PLAN }),
        json!({ "markdown": FULL_PLAN, "fixes": [] }),
    ] {
        let (err, out) = mcp.call("create_plan", args);
        assert!(err, "{out}");
        let msg = out.as_str().unwrap();
        for word in ["feature_id", "fixes", "small"] {
            assert!(msg.contains(word), "{word} missing in {msg}");
        }
    }
    assert!(md_files(&env.plans().join("my-repo")).is_empty());
}

#[test]
fn create_plan_with_feature_id_still_works() {
    let env = Env::new();
    let (feature_id, dir) = feature_in(&env, "my-repo", "Reviews");
    let mut mcp = Mcp::start(&env);
    let (err, out) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "feature_id": feature_id }),
    );
    assert!(!err, "{out}");
    assert_eq!(
        Path::new(out["path"].as_str().unwrap()),
        dir.join("plan.md")
    );
}

#[test]
fn create_plan_with_fixes_writes_a_linked_flat_plan() {
    let env = Env::new();
    let (feature_id, _) = feature_in(&env, "shop", "Reviews");
    assert_eq!(feature_id, "FEAT-shop-001");
    let mut mcp = Mcp::start(&env);
    let (err, out) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "project": "shop", "fixes": ["FEAT-shop-001/FR-001"] }),
    );
    assert!(!err, "{out}");
    let path = PathBuf::from(out["path"].as_str().unwrap());
    assert_eq!(path.parent().unwrap(), env.plans().join("shop"));
    let plan = plan_atlas::plan::parse_plan(&std::fs::read(&path).unwrap(), &path);
    assert_eq!(plan.fixes, vec!["FEAT-shop-001/FR-001"]);
    assert_eq!(plan.feature, None);
    let (_, got) = mcp.call("get_plan", json!({ "plan_id": out["plan_id"] }));
    assert_eq!(got["fixes"], json!(["FEAT-shop-001/FR-001"]));
}

#[test]
fn create_plan_rejects_bad_fixes() {
    let env = Env::new();
    let (shop, _) = feature_in(&env, "shop", "Reviews");
    let (shop2, _) = feature_in(&env, "shop", "Ratings");
    let (other, _) = feature_in(&env, "other", "Elsewhere");
    let mut mcp = Mcp::start(&env);
    let cases = [
        json!({ "markdown": FULL_PLAN, "project": "shop", "fixes": ["FEAT-shop-404/FR-001"] }),
        json!({ "markdown": FULL_PLAN, "project": "shop", "fixes": [format!("{shop}/FR-404")] }),
        json!({ "markdown": FULL_PLAN, "project": "shop", "fixes": [format!("{other}/FR-001")] }),
        json!({ "markdown": FULL_PLAN, "project": "shop",
                "fixes": [format!("{shop}/FR-001"), format!("{shop2}/FR-001")] }),
        json!({ "markdown": FULL_PLAN, "project": "shop", "fixes": [format!("{shop}/FR-001")],
                "feature_id": shop }),
        json!({ "markdown": FULL_PLAN, "project": "shop", "fixes": ["not-a-ref"] }),
    ];
    for args in cases {
        let (err, out) = mcp.call("create_plan", args.clone());
        assert!(err, "{args} → {out}");
    }
    assert!(md_files(&env.plans().join("shop")).is_empty());
    assert!(!env.plans().join("shop/001-reviews/plan.md").exists());
}

fn ops_env(env: &Env) -> (Paths, Taxonomy, Store) {
    let paths = Paths::from_home(env.home());
    let tax = Taxonomy::embedded_default();
    let store = Store::open(&paths.db, Arc::new(tax.clone())).unwrap();
    (paths, tax, store)
}

#[test]
fn opening_a_fix_revokes_confirmation_and_reactivates() {
    let env = Env::new();
    let (id, dir) = feature_in(&env, "my-repo", "Reviews");
    {
        let (paths, tax, store) = ops_env(&env);
        for req in ["FR-001", "FR-002"] {
            plan_atlas::feature::ops::confirm_requirement_op(&store, &tax, &paths, &id, req, true)
                .unwrap();
        }
        let f = plan_atlas::feature::ops::record_converge_op(
            &store,
            &tax,
            &paths,
            &id,
            0,
            "2026-12-03",
        )
        .unwrap();
        assert_eq!(f.meta.status, plan_atlas::feature::FeatureStatus::Converged);
    }
    let mut mcp = Mcp::start(&env);
    let (err, out) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [format!("{id}/FR-001")] }),
    );
    assert!(!err, "{out}");
    let (_, got) = mcp.call("get_feature", json!({ "feature_id": id }));
    let f = &got["feature"];
    assert_eq!(f["meta"]["status"], "active");
    let reqs = f["derived"]["coverage"]["requirements"].as_array().unwrap();
    assert_eq!(reqs[0]["id"], "FR-001");
    assert_eq!(reqs[0]["confirmed"], false);
    // Only the fixed requirement is revoked.
    assert_eq!(reqs[1]["confirmed"], true);
    let spec = std::fs::read_to_string(dir.join("spec.md")).unwrap();
    assert!(spec.contains("status: active\n"), "{spec}");
}

#[test]
fn update_plan_cannot_change_or_drop_fixes() {
    let env = Env::new();
    let (id, _) = feature_in(&env, "my-repo", "Reviews");
    let (other, _) = feature_in(&env, "my-repo", "Ratings");
    let mut mcp = Mcp::start(&env);
    let fixes = format!("{id}/FR-001");
    let (_, out) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fixes] }),
    );
    let plan_id = out["plan_id"].as_str().unwrap().to_string();
    let path = PathBuf::from(out["path"].as_str().unwrap());
    let changed = FULL_PLAN.replace("title:", &format!("fixes: [{other}/FR-002]\ntitle:"));
    for md in [FULL_PLAN.to_string(), changed] {
        let (err, out) = mcp.call("update_plan", json!({ "plan_id": plan_id, "markdown": md }));
        assert!(!err, "{out}");
        let plan = plan_atlas::plan::parse_plan(&std::fs::read(&path).unwrap(), &path);
        assert_eq!(plan.fixes, vec![fixes.clone()]);
        let (_, got) = mcp.call("get_plan", json!({ "plan_id": plan_id }));
        assert_eq!(got["fixes"], json!([fixes]));
    }
}

#[test]
fn existing_unlinked_plan_can_still_be_updated() {
    let (_dir, paths) = indexed_home();
    let env_dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(env_dir.path().join("repo/.git")).unwrap();
    let mut mcp = Mcp::start_in(&paths.home, &env_dir.path().join("repo"));
    let md = std::fs::read_to_string(paths.plans.join("auth-gateway/2026-11-20-jwt.md"))
        .unwrap()
        .replace("Migrate sessions", "Migrate all sessions");
    let (err, out) = mcp.call(
        "update_plan",
        json!({ "plan_id": "PLAN-auth-gateway-001", "markdown": md }),
    );
    assert!(!err, "{out}");
    let (err, out) = mcp.call(
        "start_task",
        json!({ "plan_id": "PLAN-auth-gateway-001", "task_id": "TASK-003" }),
    );
    assert!(!err, "{out}");
    let (_, plan) = mcp.call("get_plan", json!({ "plan_id": "PLAN-auth-gateway-001" }));
    assert_eq!(plan["fixes"], json!([]));
    assert_eq!(plan["feature"], Value::Null);
}

#[test]
fn update_spec_passes_the_reason_through() {
    let env = Env::new();
    let (id, _) = feature_in(&env, "my-repo", "Reviews");
    let mut mcp = Mcp::start(&env);
    let (err, _) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "feature_id": id }),
    );
    assert!(!err);
    let v2 = SPEC_WITH_REQS.replace("2000", "1000");
    let (err, out) = mcp.call(
        "update_spec",
        json!({ "feature_id": id, "spec_markdown": v2 }),
    );
    assert!(err, "{out}");
    assert!(out.as_str().unwrap().contains("reason"), "{out}");
    let (err, out) = mcp.call(
        "update_spec",
        json!({ "feature_id": id, "spec_markdown": v2, "reason": "Limit cut to 1000" }),
    );
    assert!(!err, "{out}");
    let changes = &out["meta"]["changes"];
    assert_eq!(changes[0]["reason"], "Limit cut to 1000");
    assert_eq!(changes[0]["changed"], json!(["FR-002"]));
}

// --- small specs (spec-lineage §4) ---

const SMALL_SPEC: &str = "# Spec: Bump axum to 0.8

## Problem
axum 0.7 is out of support.

## Requirements
- **FR-001**: The project builds and runs with axum 0.8.

## Out of scope
- No API behaviour change.
";

#[test]
fn create_feature_small_returns_the_plan_id() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let (err, out) = mcp.call(
        "create_feature",
        json!({ "title": "Bump axum to 0.8", "spec_markdown": SMALL_SPEC, "kind": "small" }),
    );
    assert!(!err, "{out}");
    assert_eq!(out["plan_id"], "PLAN-my-repo-001");
    assert_eq!(out["meta"]["kind"], "small");
    assert_eq!(out["meta"]["status"], "active");
    let (_, plan) = mcp.call("get_plan", json!({ "plan_id": "PLAN-my-repo-001" }));
    assert_eq!(plan["tasks"][0]["covers"], json!(["FR-001"]));
}

#[test]
fn small_spec_runs_start_complete_converge() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let (_, f) = mcp.call(
        "create_feature",
        json!({ "title": "Bump axum to 0.8", "spec_markdown": SMALL_SPEC, "kind": "small" }),
    );
    let fid = f["meta"]["id"].as_str().unwrap().to_string();
    let pid = f["plan_id"].as_str().unwrap().to_string();
    let (err, _) = mcp.call(
        "start_task",
        json!({ "plan_id": pid, "task_id": "TASK-001" }),
    );
    assert!(!err);
    let (_, store) = atlas(&env);
    store.set_session_task("s1", &pid, "TASK-001").unwrap();
    ran(&store, "s1", "cargo test", true);
    let (err, out) = mcp.call(
        "complete_task",
        json!({ "plan_id": pid, "task_id": "TASK-001", "evidence": { "checks": ["cargo test"] } }),
    );
    assert!(!err, "{out}");
    assert_eq!(out["level"], "verified");
    let (err, out) = mcp.call("record_converge", json!({ "feature_id": fid, "gaps": 0 }));
    assert!(!err, "{out}");
    assert_eq!(out["meta"]["status"], "converged");
    assert_eq!(out["unverified"], 0);
}

#[test]
fn resume_tool_returns_the_brief_for_the_default_project() {
    let env = Env::new();
    let (id, _) = feature_in(&env, "my-repo", "Reviews");
    let mut mcp = Mcp::start(&env);
    let (err, out) = mcp.call("resume", json!({}));
    assert!(!err, "{out}");
    assert_eq!(out["project"], "my-repo");
    assert_eq!(out["open"][0]["id"], id.as_str());
    assert_eq!(out["selected"]["id"], id.as_str());
    let instructions = out["instructions"].as_array().unwrap();
    assert!(
        instructions
            .iter()
            .any(|i| i.as_str().unwrap().contains("get_feature")),
        "{out}"
    );
    let (err, out) = mcp.call("resume", json!({ "id": "PLAN-my-repo-404" }));
    assert!(err, "{out}");
}

#[test]
fn server_instructions_say_to_resume_first() {
    let env = Env::new();
    let mcp = Mcp::start(&env);
    let text = mcp.init["instructions"].as_str().unwrap();
    assert!(text.contains("call resume first"), "{text}");
    assert!(
        text.contains("fixes") && text.contains("kind \"small\""),
        "{text}"
    );
}

/// Review I-1: deleting a feature folder by hand must not let the next
/// feature take its number, or the orphaned fix plan would attach to it.
#[test]
fn feature_number_with_fix_plans_is_not_reused() {
    let env = Env::new();
    let (old_id, old_dir) = feature_in(&env, "my-repo", "Old feature");
    let mut mcp = Mcp::start(&env);
    let (err, out) = mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [format!("{old_id}/FR-001")] }),
    );
    assert!(!err, "{out}");
    std::fs::remove_dir_all(&old_dir).unwrap();

    let (err, out) = mcp.call(
        "create_feature",
        json!({ "title": "Bump axum to 0.8", "spec_markdown": SMALL_SPEC, "kind": "small" }),
    );
    assert!(!err, "{out}");
    let new_id = out["meta"]["id"].as_str().unwrap();
    assert_ne!(new_id, old_id);
    let (_, f) = mcp.call("get_feature", json!({ "feature_id": new_id }));
    assert!(
        f["feature"]["fix_plans"].as_array().unwrap().is_empty(),
        "{f}"
    );
}

// ------------------------------------------------- token diet (get_feature view, get_doc, get_requirements)

const DIET_SPEC: &str = "# Feature Specification: Reviews

## User Scenarios & Testing
### User Story 1 - Write a review (Priority: P1)
A shopper writes a review of a product they bought.

## Requirements
- **FR-001**: Shoppers can post a review.
- **FR-002**: Reviews are at most 2000 characters.
";

const DIET_PLAN: &str = "---
title: Reviews
tags: [type/feature]
---
## 01. Overview

Reviews.

## 02. Requirements & Scope

FR-001, FR-002.

## 03. Technical Analysis

Analysis.

## 04. Task Breakdown

### TASK-001: Post a review
- complexity: 2
- status: todo
- story: US1
- covers: [FR-001]

Build the endpoint that stores a review.

## 05. Risks & Rollback

Rollback.
";

/// A feature with DIET_SPEC over MCP: track confirmed, and unless
/// `with_plan` is false a plan, a research doc and a ui checklist.
fn diet_feature(mcp: &mut Mcp, with_plan: bool) -> String {
    let (err, f) = mcp.call(
        "create_feature",
        json!({ "title": "Reviews", "spec_markdown": DIET_SPEC }),
    );
    assert!(!err, "{f}");
    let id = f["meta"]["id"].as_str().unwrap().to_string();
    let (err, f) = mcp.call(
        "set_track",
        json!({ "feature_id": id, "proposed": ["checklist"],
                "reasons": { "checklist": "touches the UI" }, "confirmed": true }),
    );
    assert!(!err, "{f}");
    if with_plan {
        let (err, p) = mcp.call(
            "create_plan",
            json!({ "markdown": DIET_PLAN, "feature_id": id }),
        );
        assert!(!err, "{p}");
        let (err, d) = mcp.call(
            "write_doc",
            json!({ "feature_id": id, "path": "research.md", "step": "plan",
                    "markdown": "# Research\n\nWe compared three storage options.\n" }),
        );
        assert!(!err, "{d}");
        let (err, c) = mcp.call(
            "write_checklist",
            json!({ "feature_id": id, "domain": "ui",
                    "markdown": "# UI checklist\n\n- [ ] CHK001 Is the empty state specified?\n" }),
        );
        assert!(!err, "{c}");
    }
    id
}

#[test]
fn get_feature_summary_drops_bodies() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let (err, full) = mcp.call("get_feature", json!({ "feature_id": id }));
    assert!(!err, "{full}");
    let (err, out) = mcp.call(
        "get_feature",
        json!({ "feature_id": id, "view": "summary" }),
    );
    assert!(!err, "{out}");

    let f = &out["feature"];
    assert!(f["spec"]["sections"][0].get("body_md").is_none(), "{out}");
    assert!(f["spec"]["sections"][0]["title"].is_string(), "{out}");
    assert_eq!(f["spec"]["requirements"][0]["id"], "FR-001");
    assert_eq!(f["docs"][0]["path"], "research.md");
    assert!(f["docs"][0].get("sections").is_none(), "{out}");
    let ui = f["checklists"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["domain"] == "ui")
        .unwrap();
    assert_eq!(ui["total"], 1);
    assert_eq!(ui["ticked"], 0);
    assert!(ui.get("items").is_none(), "{out}");
    assert_eq!(f["derived"]["gate_open"], false);
    assert_eq!(out["plan"]["tasks"][0]["id"], "TASK-001");
    assert_eq!(out["plan"]["tasks"][0]["covers"], json!(["FR-001"]));
    assert!(out["plan"]["tasks"][0].get("body_md").is_none(), "{out}");
    // The ratio on a realistic feature is measured by scripts/token-bench.sh;
    // this fixture is too small for metadata not to dominate.
    assert!(
        out.to_string().len() < full.to_string().len(),
        "summary {} vs full {}",
        out.to_string().len(),
        full.to_string().len()
    );
}

#[test]
fn get_feature_default_view_is_full() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let (_, default) = mcp.call("get_feature", json!({ "feature_id": id }));
    let (err, full) = mcp.call("get_feature", json!({ "feature_id": id, "view": "full" }));
    assert!(!err, "{full}");
    assert_eq!(default, full);
    assert!(default["feature"]["spec"]["sections"][0]["body_md"].is_string());
}

#[test]
fn get_feature_rejects_unknown_view() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, false);
    let resp = mcp.request(
        "tools/call",
        json!({ "name": "get_feature", "arguments": { "feature_id": id, "view": "tiny" } }),
    );
    let refused = resp.get("error").is_some() || resp["result"]["isError"] == true;
    assert!(refused, "{resp}");
}

#[test]
fn get_feature_summary_without_plan() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, false);
    let (err, out) = mcp.call(
        "get_feature",
        json!({ "feature_id": id, "view": "summary" }),
    );
    assert!(!err, "{out}");
    assert!(out["plan"].is_null(), "{out}");
    assert_eq!(out["feature"]["meta"]["id"], id);
}

#[test]
fn get_doc_returns_markdown() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let (err, w) = mcp.call(
        "write_doc",
        json!({ "feature_id": id, "path": "data-model.md", "step": "plan",
                "markdown": "# Data model\n\nEntity Review.\n" }),
    );
    assert!(!err, "{w}");
    let (err, d) = mcp.call(
        "get_doc",
        json!({ "feature_id": id, "path": "data-model.md" }),
    );
    assert!(!err, "{d}");
    assert_eq!(d["path"], "data-model.md");
    assert_eq!(d["title"], "Data model");
    assert_eq!(d["step"], "plan");
    let md = d["markdown"].as_str().unwrap();
    assert!(md.contains("Entity Review."), "{md}");
    assert!(!md.contains("---"), "frontmatter leaked: {md}");
}

#[test]
fn get_doc_rejects_paths_outside_docs() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    for path in [
        "../spec.md",
        "/etc/passwd",
        "spec.md",
        "checklists/ui.md",
        "evidence/x.md",
        "docs/../../spec.md",
    ] {
        let (err, out) = mcp.call("get_doc", json!({ "feature_id": id, "path": path }));
        assert!(err, "{path} was read: {out}");
    }
}

#[test]
fn get_doc_missing_file_is_not_found() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let (err, out) = mcp.call(
        "get_doc",
        json!({ "feature_id": id, "path": "quickstart.md" }),
    );
    assert!(err, "{out}");
    assert!(out.to_string().contains("not found"), "{out}");
}

#[test]
fn get_requirements_returns_text_state_and_tasks() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let (err, out) = mcp.call(
        "get_requirements",
        json!({ "feature_id": id, "ids": ["FR-001"] }),
    );
    assert!(!err, "{out}");
    assert_eq!(out["feature_id"], id);
    let reqs = out["requirements"].as_array().unwrap();
    assert_eq!(reqs.len(), 1, "{out}");
    assert_eq!(reqs[0]["id"], "FR-001");
    assert!(
        reqs[0]["text"].as_str().unwrap().contains("post a review"),
        "{out}"
    );
    assert_eq!(reqs[0]["state"], "planned");
    assert_eq!(reqs[0]["tasks"], json!(["TASK-001"]));
    assert!(reqs[0]["changed_at"].is_null(), "{out}");
    assert_eq!(out["unknown"], json!([]));

    let changed = DIET_SPEC.replace(
        "Shoppers can post a review.",
        "Shoppers can post one review per product.",
    );
    let (err, u) = mcp.call(
        "update_spec",
        json!({ "feature_id": id, "spec_markdown": changed, "reason": "one per product" }),
    );
    assert!(!err, "{u}");
    let (_, out) = mcp.call(
        "get_requirements",
        json!({ "feature_id": id, "ids": ["FR-001"] }),
    );
    assert!(
        out["requirements"][0]["text"]
            .as_str()
            .unwrap()
            .contains("one review per product"),
        "{out}"
    );
    assert!(out["requirements"][0]["changed_at"].is_string(), "{out}");
}

#[test]
fn get_requirements_reports_unknown_ids() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let (err, out) = mcp.call(
        "get_requirements",
        json!({ "feature_id": id, "ids": ["FR-002", "FR-999"] }),
    );
    assert!(!err, "{out}");
    let reqs = out["requirements"].as_array().unwrap();
    assert_eq!(reqs.len(), 1, "{out}");
    assert_eq!(reqs[0]["id"], "FR-002");
    assert_eq!(out["unknown"], json!(["FR-999"]));
}

#[test]
fn get_requirements_all_when_ids_omitted() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let (err, out) = mcp.call("get_requirements", json!({ "feature_id": id }));
    assert!(!err, "{out}");
    let ids: Vec<&str> = out["requirements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["FR-001", "FR-002"]);
}

#[cfg(unix)]
#[test]
fn get_doc_does_not_follow_symlinks_out_of_the_feature() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let dir = std::fs::read_dir(env.plans().join("my-repo"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.join("spec.md").is_file())
        .unwrap();
    let outside = env.dir.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("leak.md"), "# Leak\n\nSECRET-DIR\n").unwrap();
    std::fs::write(outside.join("secret.md"), "# Secret\n\nSECRET-FILE\n").unwrap();
    std::os::unix::fs::symlink(&outside, dir.join("docs")).unwrap();
    std::os::unix::fs::symlink(outside.join("secret.md"), dir.join("quickstart.md")).unwrap();
    for path in ["docs/leak.md", "quickstart.md"] {
        let (err, out) = mcp.call("get_doc", json!({ "feature_id": id, "path": path }));
        assert!(err, "{path} followed a symlink: {out}");
        assert!(!out.to_string().contains("SECRET"), "{path}: {out}");
    }
}

// ------------------------------------------- token diet: start_task / complete_task view

#[test]
fn start_task_default_returns_the_whole_plan() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let fix = fix_target(&env);
    mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fix] }),
    );
    let (err, out) = mcp.call(
        "start_task",
        json!({ "plan_id": PID, "task_id": "TASK-001" }),
    );
    assert!(!err, "{out}");
    assert_eq!(out["id"], PID);
    assert!(out["sections"].is_array(), "{out}");
    assert_eq!(out["tasks"][0]["status"], "in_progress");
}

#[test]
fn start_task_summary_returns_only_the_task_with_its_body() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let fix = fix_target(&env);
    mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fix] }),
    );
    let (err, out) = mcp.call(
        "start_task",
        json!({ "plan_id": PID, "task_id": "TASK-001", "view": "summary" }),
    );
    assert!(!err, "{out}");
    assert_eq!(out["plan_id"], PID);
    assert_eq!(out["task"]["id"], "TASK-001");
    assert_eq!(out["task"]["status"], "in_progress");
    assert!(
        out["task"]["body_md"]
            .as_str()
            .unwrap()
            .contains("Build it."),
        "{out}"
    );
    assert_eq!(out["progress"], json!({ "done": 0, "total": 1 }));
    assert!(
        out.get("sections").is_none() && out.get("tasks").is_none(),
        "{out}"
    );
}

#[test]
fn complete_task_summary_keeps_level_and_hints() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let store = started(&env, &mut mcp);
    ran(&store, "s1", "cargo test", true);
    let (err, out) = mcp.call(
        "complete_task",
        json!({ "plan_id": PID, "task_id": "TASK-001", "view": "summary",
                "evidence": { "checks": ["cargo test"] } }),
    );
    assert!(!err, "{out}");
    assert_eq!(out["plan_id"], PID);
    assert_eq!(out["task_id"], "TASK-001");
    assert_eq!(out["status"], "done");
    assert_eq!(out["level"], "verified");
    assert!(out["hints"].is_array(), "{out}");
    assert_eq!(out["progress"], json!({ "done": 1, "total": 1 }));
    assert!(out.get("plan").is_none(), "{out}");
}

#[test]
fn complete_task_summary_is_still_refused_on_a_failed_check() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let store = started(&env, &mut mcp);
    ran(&store, "s1", "cargo test --lib", false);
    let (err, out) = mcp.call(
        "complete_task",
        json!({ "plan_id": PID, "task_id": "TASK-001", "view": "summary",
                "evidence": { "checks": ["cargo test --lib"] } }),
    );
    assert!(err, "{out}");
    assert!(out.as_str().unwrap().contains("cargo test --lib"), "{out}");
}

#[test]
fn task_tools_reject_unknown_view() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let fix = fix_target(&env);
    mcp.call(
        "create_plan",
        json!({ "markdown": FULL_PLAN, "fixes": [fix] }),
    );
    for tool in ["start_task", "complete_task"] {
        let resp = mcp.request(
            "tools/call",
            json!({ "name": tool, "arguments": { "plan_id": PID, "task_id": "TASK-001", "view": "compact" } }),
        );
        let refused = resp.get("error").is_some() || resp["result"]["isError"] == true;
        assert!(refused, "{tool}: {resp}");
    }
}

#[test]
fn get_requirements_empty_ids_returns_none() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let (err, out) = mcp.call("get_requirements", json!({ "feature_id": id, "ids": [] }));
    assert!(!err, "{out}");
    assert_eq!(out["requirements"], json!([]), "{out}");
    assert_eq!(out["unknown"], json!([]));
}

#[test]
fn get_doc_reads_metadata_from_the_file() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let dir = std::fs::read_dir(env.plans().join("my-repo"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.join("spec.md").is_file())
        .unwrap();
    // Written behind the server's back: the index does not know it yet.
    std::fs::write(
        dir.join("quickstart.md"),
        "---\nstep: plan\ntask: TASK-001\n---\n# Quick start\n\nRun it.\n",
    )
    .unwrap();
    let (err, d) = mcp.call(
        "get_doc",
        json!({ "feature_id": id, "path": "quickstart.md" }),
    );
    assert!(!err, "{d}");
    assert_eq!(d["title"], "Quick start");
    assert_eq!(d["step"], "plan");
    assert_eq!(d["task"], "TASK-001");
    assert!(
        d["markdown"].as_str().unwrap().starts_with("# Quick start"),
        "{d}"
    );
}

/// A `### TASK-…:` heading outside section 04 is not a task: start_task with
/// the summary view must refuse it without writing the plan.
#[test]
fn start_task_summary_refuses_a_non_task_before_writing() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let fix = fix_target(&env);
    let md = FULL_PLAN.replace(
        "Rollback.\n",
        "Rollback.\n\n### TASK-002: Not a task\n\nNotes.\n",
    );
    let (err, p) = mcp.call("create_plan", json!({ "markdown": md, "fixes": [fix] }));
    assert!(!err, "{p}");
    let path = PathBuf::from(p["path"].as_str().unwrap());
    let before = std::fs::read_to_string(&path).unwrap();
    let (err, out) = mcp.call(
        "start_task",
        json!({ "plan_id": PID, "task_id": "TASK-002", "view": "summary" }),
    );
    assert!(err, "{out}");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        before,
        "plan was written"
    );
}

// ------------------------------------------------- token diet round 3 (compact plan, converge summary)

fn diet_plan_id(mcp: &mut Mcp, feature_id: &str) -> String {
    let (err, f) = mcp.call(
        "get_feature",
        json!({ "feature_id": feature_id, "view": "summary" }),
    );
    assert!(!err, "{f}");
    f["plan"]["id"].as_str().unwrap().to_string()
}

fn task_section(plan: &Value) -> &Value {
    plan["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["title"] == "04. Task Breakdown")
        .unwrap()
}

#[test]
fn get_plan_compact_drops_task_section_bodies_only() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let pid = diet_plan_id(&mut mcp, &id);
    let (err, full) = mcp.call("get_plan", json!({ "plan_id": pid }));
    assert!(!err, "{full}");
    let (err, out) = mcp.call("get_plan", json!({ "plan_id": pid, "view": "compact" }));
    assert!(!err, "{out}");

    let kid = &task_section(&out)["children"][0];
    assert_eq!(kid["title"], "TASK-001: Post a review");
    assert_eq!(kid["body_md"], "", "{out}");
    assert!(
        task_section(&full)["children"][0]["body_md"]
            .as_str()
            .unwrap()
            .contains("Build the endpoint"),
        "{full}"
    );
    // The task keeps its body and metadata; the other sections keep theirs.
    assert_eq!(out["tasks"], full["tasks"]);
    assert_eq!(out["sections"][0], full["sections"][0]);
    assert!(out.to_string().len() < full.to_string().len());
}

#[test]
fn get_plan_default_view_is_full() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let pid = diet_plan_id(&mut mcp, &id);
    let (_, default) = mcp.call("get_plan", json!({ "plan_id": pid }));
    let (err, full) = mcp.call("get_plan", json!({ "plan_id": pid, "view": "full" }));
    assert!(!err, "{full}");
    assert_eq!(default, full);
}

#[test]
fn get_feature_compact_is_full_feature_with_compact_plan() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let pid = diet_plan_id(&mut mcp, &id);
    let (_, full) = mcp.call("get_feature", json!({ "feature_id": id }));
    let (err, out) = mcp.call(
        "get_feature",
        json!({ "feature_id": id, "view": "compact" }),
    );
    assert!(!err, "{out}");
    let (_, plan) = mcp.call("get_plan", json!({ "plan_id": pid, "view": "compact" }));
    assert_eq!(out["feature"], full["feature"]);
    assert_eq!(out["plan"], plan);
}

#[test]
fn record_converge_summary_has_the_round_and_open_requirements_only() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let (err, out) = mcp.call(
        "record_converge",
        json!({ "feature_id": id, "gaps": 1, "view": "summary" }),
    );
    assert!(!err, "{out}");
    assert_eq!(out["feature_id"], json!(id));
    assert_eq!(out["status"], "active");
    assert_eq!(
        out["round"],
        json!({ "round": 1, "gaps": 1, "unverified": 2, "at": out["round"]["at"] })
    );
    assert_eq!(out["unverified"], 2);
    let open = out["open_requirements"].as_array().unwrap();
    assert_eq!(open.len(), 2);
    assert_eq!(open[0]["id"], "FR-001");
    assert!(open[0]["next"].is_string());
    assert!(
        out.get("spec").is_none() && out.get("meta").is_none(),
        "{out}"
    );

    // The default stays the full feature.
    let (err, full) = mcp.call("record_converge", json!({ "feature_id": id, "gaps": 1 }));
    assert!(!err, "{full}");
    assert!(
        full["spec"].is_object() && full["meta"].is_object(),
        "{full}"
    );
}

// ------------------------------------------------- token diet round 4 (summary results of write tools)

/// The write-tool summary: what the workflow skills read back, nothing else.
fn assert_write_summary(out: &Value, id: &str) {
    assert_eq!(out["feature_id"], json!(id), "{out}");
    assert!(out["status"].is_string(), "{out}");
    assert!(out["track"]["proposed"].is_array(), "{out}");
    assert!(out["requirements"].is_array(), "{out}");
    assert!(out["warnings"].is_array(), "{out}");
    for big in ["meta", "spec", "derived", "evidence"] {
        assert!(out.get(big).is_none(), "{big} in {out}");
    }
}

#[test]
fn create_feature_summary_returns_the_id_and_requirement_ids() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let (err, out) = mcp.call(
        "create_feature",
        json!({ "title": "Reviews", "spec_markdown": DIET_SPEC, "view": "summary" }),
    );
    assert!(!err, "{out}");
    let id = out["feature_id"].as_str().unwrap().to_string();
    assert_write_summary(&out, &id);
    assert_eq!(out["requirements"], json!(["FR-001", "FR-002"]));
    assert_eq!(out["plan_id"], Value::Null);
}

#[test]
fn create_feature_small_summary_carries_the_plan_id() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let (err, out) = mcp.call(
        "create_feature",
        json!({ "title": "Bump", "kind": "small", "view": "summary", "spec_markdown":
            "# Spec: Bump\n## Problem\nOld.\n## Requirements\n- **FR-001**: Use v2.\n## Out of scope\n- Nothing.\n" }),
    );
    assert!(!err, "{out}");
    assert!(
        out["plan_id"]
            .as_str()
            .is_some_and(|p| p.starts_with("PLAN-")),
        "{out}"
    );
}

#[test]
fn set_track_summary_shows_the_track() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, false);
    let (err, out) = mcp.call(
        "set_track",
        json!({ "feature_id": id, "proposed": ["analyze"], "view": "summary",
                "reasons": { "analyze": "2 stories" }, "confirmed": true }),
    );
    assert!(!err, "{out}");
    assert_write_summary(&out, &id);
    assert_eq!(out["track"]["proposed"], json!(["analyze"]));
    assert_eq!(out["track"]["confirmed"], true);
}

#[test]
fn update_spec_summary_shows_the_last_change() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let spec = DIET_SPEC.replace("2000 characters", "1000 characters");
    let (err, out) = mcp.call(
        "update_spec",
        json!({ "feature_id": id, "spec_markdown": spec, "reason": "shorter", "view": "summary" }),
    );
    assert!(!err, "{out}");
    assert_write_summary(&out, &id);
    assert_eq!(out["last_change"]["reason"], "shorter");
    assert_eq!(out["last_change"]["changed"], json!(["FR-002"]));
}

#[test]
fn write_doc_and_checklist_summaries_list_paths_and_counts() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let (err, out) = mcp.call(
        "write_doc",
        json!({ "feature_id": id, "path": "data-model.md", "step": "plan", "view": "summary",
                "markdown": "# Data model\n\nA review has a rating.\n" }),
    );
    assert!(!err, "{out}");
    assert_write_summary(&out, &id);
    assert!(
        out["docs"]
            .as_array()
            .unwrap()
            .contains(&json!("data-model.md")),
        "{out}"
    );
    let (err, out) = mcp.call(
        "write_checklist",
        json!({ "feature_id": id, "domain": "api", "view": "summary",
                "markdown": "- [ ] CHK001 Are error codes specified?\n" }),
    );
    assert!(!err, "{out}");
    let api = out["checklists"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["domain"] == "api")
        .unwrap()
        .clone();
    assert_eq!(
        (api["total"].clone(), api["ticked"].clone()),
        (json!(1), json!(0))
    );
}

#[test]
fn write_tools_default_to_the_full_feature() {
    let env = Env::new();
    let mut mcp = Mcp::start(&env);
    let id = diet_feature(&mut mcp, true);
    let (err, full) = mcp.call(
        "write_doc",
        json!({ "feature_id": id, "path": "quickstart.md", "step": "plan",
                "markdown": "# Quickstart\n\nRun it.\n" }),
    );
    assert!(!err, "{full}");
    assert!(
        full["meta"].is_object() && full["spec"].is_object(),
        "{full}"
    );
    let (_, summary) = mcp.call(
        "write_doc",
        json!({ "feature_id": id, "path": "quickstart.md", "step": "plan", "view": "summary",
                "markdown": "# Quickstart\n\nRun it.\n" }),
    );
    assert!(
        summary.to_string().len() * 3 < full.to_string().len(),
        "{summary}"
    );
}
