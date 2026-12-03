//! Completing a task with evidence (spec §7.3, §7.2, §4.1).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use plan_atlas::config::Paths;
use plan_atlas::evidence::ops::{EvidenceInput, complete_task_op};
use plan_atlas::evidence::verify::cmd_hash;
use plan_atlas::evidence::{
    CheckResult, Completion, TaskLevel, Via, completions_path, read_completions,
};
use plan_atlas::feature::ops::create_feature_op;
use plan_atlas::index::index_file;
use plan_atlas::ops::{OpError, set_task_status_op};
use plan_atlas::plan::{TaskStatus, parse_plan};
use plan_atlas::store::{EventKind, HookEvent, Store, now_ms};
use plan_atlas::taxonomy::Taxonomy;
use tempfile::TempDir;

const SPEC: &str = "# Feature Specification: Product reviews

## Requirements
- **FR-001**: Shoppers can post a review.
";

const PLAN: &str = "---
id: PLAN-shop-001
project: shop
title: Reviews plan
feature: 001-product-reviews
---
## 04. Task Breakdown

### TASK-001: Review model
- complexity: 2
- status: todo
- covers: FR-001

Body.

### TASK-002: Review list
- complexity: 2
- status: todo

Body.
";

const PLAIN: &str = "---
id: PLAN-shop-009
project: shop
title: Plain plan
---
## 04. Task Breakdown

### TASK-001: Something small
- complexity: 1
- status: todo

Body.
";

const PID: &str = "PLAN-shop-001";
const TID: &str = "TASK-001";

struct Env {
    _dir: TempDir,
    paths: Paths,
    store: Store,
    tax: Taxonomy,
    plan_path: PathBuf,
}

impl Env {
    fn new() -> Env {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::from_home(dir.path().to_path_buf());
        paths.ensure().unwrap();
        let tax = Taxonomy::embedded_default();
        let store = Store::open(&paths.db, Arc::new(tax.clone())).unwrap();
        let f = create_feature_op(
            &store,
            &tax,
            &paths,
            "shop",
            "Product reviews",
            None,
            SPEC,
            None,
            plan_atlas::feature::FeatureKind::Feature,
            "2026-12-03",
        )
        .unwrap();
        assert_eq!(f.meta.feature, "001-product-reviews");
        let plan_path = f.dir.join("plan.md");
        std::fs::write(&plan_path, PLAN).unwrap();
        index_file(&store, &tax, &paths.plans, &plan_path).unwrap();
        Env {
            _dir: dir,
            paths,
            store,
            tax,
            plan_path,
        }
    }

    fn set(&self, status: TaskStatus, via: Via) {
        set_task_status_op(&self.store, &self.tax, &self.paths, PID, TID, status, via).unwrap();
    }

    /// Start the task and link session `s1` to it, as `start_task` + the hook do.
    fn start(&self) {
        self.set(TaskStatus::InProgress, Via::Mcp);
        self.store.set_session_task("s1", PID, TID).unwrap();
    }

    fn ran(&self, cmd: &str, ok: bool) -> bool {
        self.store
            .insert_post_tool(&HookEvent {
                at: now_ms(),
                session_id: "s1".into(),
                agent_id: "main".into(),
                role: "main".into(),
                kind: EventKind::PostTool,
                tool: None,
                step: None,
                ok: Some(ok),
                cmd_hash: Some(cmd_hash(cmd)),
            })
            .unwrap()
    }

    fn complete(
        &self,
        evidence: Option<EvidenceInput>,
        cwd: Option<&Path>,
    ) -> Result<plan_atlas::evidence::ops::CompleteOutcome, OpError> {
        complete_task_op(
            &self.store,
            &self.tax,
            &self.paths,
            PID,
            TID,
            evidence,
            Via::Mcp,
            cwd,
        )
    }

    fn evidence_path(&self) -> PathBuf {
        completions_path(&self.plan_path, PID)
    }

    fn current(&self) -> Completion {
        read_completions(&self.evidence_path()).0[TID].clone()
    }

    fn status(&self) -> TaskStatus {
        let plan = parse_plan(&std::fs::read(&self.plan_path).unwrap(), &self.plan_path);
        plan.tasks.iter().find(|t| t.id == TID).unwrap().status
    }
}

fn checks(cmds: &[&str]) -> Option<EvidenceInput> {
    Some(EvidenceInput {
        checks: cmds.iter().map(|c| c.to_string()).collect(),
        ..Default::default()
    })
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

#[test]
fn completing_without_evidence_writes_empty_completion() {
    let env = Env::new();
    let out = env.complete(None, None).unwrap();
    let task = out.plan.tasks.iter().find(|t| t.id == TID).unwrap();
    assert_eq!(task.status, TaskStatus::Done);
    assert_eq!(out.level, TaskLevel::Claimed);
    let text = std::fs::read_to_string(env.evidence_path()).unwrap();
    assert_eq!(text.lines().count(), 1);
    let c = env.current();
    assert_eq!(c.via, Via::Mcp);
    assert_eq!(c.covers, vec!["FR-001".to_string()]);
    assert!(c.commits.is_empty() && c.checks.is_empty());
    assert_eq!(c.edits_observed, 0);
    // A feature's task: the result says it will count as claimed.
    assert!(
        out.hints.iter().any(|h| h.contains("claimed")),
        "{:?}",
        out.hints
    );
}

#[test]
fn completion_time_has_milliseconds() {
    let env = Env::new();
    env.complete(None, None).unwrap();
    let at = env.current().at;
    let time = at.split('T').nth(1).unwrap_or_default().as_bytes().to_vec();
    assert!(
        time.len() > 12 && time[8] == b'.' && time[9..12].iter().all(u8::is_ascii_digit),
        "{at}"
    );
    assert!(plan_atlas::lineage::rfc3339_nanos(&at).is_some(), "{at}");
}

#[test]
fn verified_commit_makes_task_implemented() {
    let env = Env::new();
    let repo = tempfile::tempdir().unwrap();
    let r = repo.path();
    git(r, &["init", "-q"]);
    git(r, &["config", "user.name", "Test"]);
    git(r, &["config", "user.email", "test@example.com"]);
    git(r, &["config", "commit.gpgsign", "false"]);
    std::fs::write(r.join("a.rs"), "fn a() {}\n").unwrap();
    git(r, &["add", "a.rs"]);
    git(r, &["commit", "-q", "-m", "a"]);
    let sha = git(r, &["rev-parse", "HEAD"]);
    let ev = EvidenceInput {
        commits: vec![sha[..7].to_string()],
        ..Default::default()
    };
    let out = env.complete(Some(ev), Some(r)).unwrap();
    assert_eq!(out.level, TaskLevel::Implemented);
    let c = env.current();
    assert!(c.commits[0].verified);
    assert_eq!(c.commits[0].sha, sha);
    assert_eq!(c.commits[0].files, vec!["a.rs".to_string()]);
}

#[test]
fn observed_passing_check_makes_task_verified() {
    let env = Env::new();
    env.start();
    assert!(env.ran("cargo test review", true));
    let out = env.complete(checks(&["cargo  test review"]), None).unwrap();
    assert_eq!(out.level, TaskLevel::Verified);
    let c = env.current();
    assert_eq!(c.checks[0].command, "cargo  test review");
    assert_eq!(c.checks[0].result, CheckResult::Pass);
    assert!(c.checks[0].observed_at.is_some());
}

#[test]
fn unobserved_check_stays_claimed_and_hints_setup() {
    let env = Env::new();
    let out = env.complete(checks(&["cargo test"]), None).unwrap();
    assert_eq!(out.level, TaskLevel::Claimed);
    assert_eq!(env.current().checks[0].result, CheckResult::Unobserved);
    assert!(
        out.hints.iter().any(|h| h.contains("plan-atlas setup")),
        "{:?}",
        out.hints
    );
}

#[test]
fn failed_check_refuses_and_changes_nothing() {
    let env = Env::new();
    env.start();
    let before = std::fs::read(&env.plan_path).unwrap();
    assert!(env.ran("cargo test", false));
    let err = env.complete(checks(&["cargo test"]), None).unwrap_err();
    match &err {
        OpError::Invalid(m) => assert!(m.contains("cargo test"), "{m}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(env.status(), TaskStatus::InProgress);
    assert_eq!(std::fs::read(&env.plan_path).unwrap(), before);
    assert!(!env.evidence_path().exists());
    // The session is still linked: a rerun is recorded.
    assert!(env.ran("cargo test", true));
}

#[test]
fn rerun_after_refusal_is_accepted() {
    let env = Env::new();
    env.start();
    env.ran("cargo test", false);
    assert!(env.complete(checks(&["cargo test"]), None).is_err());
    env.ran("cargo test", true);
    let out = env.complete(checks(&["cargo test"]), None).unwrap();
    assert_eq!(out.level, TaskLevel::Verified);
}

#[test]
fn pass_before_reopen_does_not_count() {
    let env = Env::new();
    env.start();
    env.ran("cargo test", true);
    let out = env.complete(checks(&["cargo test"]), None).unwrap();
    assert_eq!(out.level, TaskLevel::Verified);
    env.start(); // reopen: new start marker
    let out = env.complete(checks(&["cargo test"]), None).unwrap();
    assert_eq!(env.current().checks[0].result, CheckResult::Unobserved);
    assert_eq!(out.level, TaskLevel::Claimed);
}

#[test]
fn reopen_then_close_from_web_drops_old_evidence() {
    let env = Env::new();
    env.start();
    env.ran("cargo test", true);
    assert_eq!(
        env.complete(checks(&["cargo test"]), None).unwrap().level,
        TaskLevel::Verified
    );
    env.set(TaskStatus::Todo, Via::Web);
    env.set(TaskStatus::Done, Via::Web);
    let c = env.current();
    assert_eq!(c.via, Via::Web);
    assert_eq!(
        plan_atlas::evidence::task_level(Some(&c)),
        TaskLevel::Claimed
    );
    assert_eq!(env.status(), TaskStatus::Done);
}

#[test]
fn success_removes_the_tasks_session_links() {
    let env = Env::new();
    env.start();
    env.store.set_session_task("s2", PID, TID).unwrap();
    env.store.set_session_task("s3", PID, "TASK-002").unwrap();
    env.complete(None, None).unwrap();
    let ev = |s: &str| HookEvent {
        at: now_ms(),
        session_id: s.into(),
        agent_id: "main".into(),
        role: "main".into(),
        kind: EventKind::PostTool,
        tool: None,
        step: None,
        ok: Some(true),
        cmd_hash: Some("h".into()),
    };
    assert!(!env.store.insert_post_tool(&ev("s1")).unwrap());
    assert!(!env.store.insert_post_tool(&ev("s2")).unwrap());
    assert!(env.store.insert_post_tool(&ev("s3")).unwrap());
}

#[test]
fn over_limit_input_is_invalid() {
    let env = Env::new();
    let long = "x".repeat(501);
    let cases = [
        EvidenceInput {
            checks: (0..11).map(|i| format!("check {i}")).collect(),
            ..Default::default()
        },
        EvidenceInput {
            checks: vec![long.clone()],
            ..Default::default()
        },
        EvidenceInput {
            commits: (0..21).map(|i| format!("{i:07x}")).collect(),
            ..Default::default()
        },
        EvidenceInput {
            note: Some(long.clone()),
            ..Default::default()
        },
    ];
    for ev in cases {
        let r = env.complete(Some(ev.clone()), None);
        assert!(matches!(r, Err(OpError::Invalid(_))), "{ev:?}: {r:?}");
    }
    assert!(!env.evidence_path().exists());
    assert_eq!(env.status(), TaskStatus::Todo);
    // Exactly at the limits is fine.
    let ok = EvidenceInput {
        checks: (0..10).map(|_| "y".repeat(500)).collect(),
        commits: (0..20).map(|i| format!("{i:07x}")).collect(),
        note: Some("z".repeat(500)),
    };
    env.complete(Some(ok), None).unwrap();
}

#[test]
fn plain_plan_evidence_lands_next_to_the_plan() {
    let env = Env::new();
    let path = env.paths.plans.join("shop/2026-12-03-plain.md");
    std::fs::write(&path, PLAIN).unwrap();
    index_file(&env.store, &env.tax, &env.paths.plans, &path).unwrap();
    let out = complete_task_op(
        &env.store,
        &env.tax,
        &env.paths,
        "PLAN-shop-009",
        TID,
        None,
        Via::Cli,
        None,
    )
    .unwrap();
    assert_eq!(out.level, TaskLevel::Claimed);
    // Plain plans are never nagged about evidence.
    assert!(out.hints.is_empty(), "{:?}", out.hints);
    let file = env.paths.plans.join("shop/evidence/PLAN-shop-009.jsonl");
    assert!(file.is_file());
    assert_eq!(read_completions(&file).0[TID].via, Via::Cli);
}

#[test]
fn unknown_task_is_not_found() {
    let env = Env::new();
    let r = complete_task_op(
        &env.store,
        &env.tax,
        &env.paths,
        PID,
        "TASK-404",
        None,
        Via::Mcp,
        None,
    );
    assert!(matches!(r, Err(OpError::NotFound(_))), "{r:?}");
    assert!(!env.evidence_path().exists());
}

/// `update_plan` marking a task done: the completion is appended before the
/// write, but the session link is removed only after it (spec §7.2), so a
/// failed write leaves the task linked.
#[test]
fn update_plan_unlinks_only_after_the_write() {
    use plan_atlas::evidence::ops::{note_status_changes, unlink_done_tasks};
    let env = Env::new();
    env.start();
    let text = std::fs::read_to_string(&env.plan_path).unwrap();
    let old = parse_plan(text.as_bytes(), &env.plan_path);
    let done = text.replacen("- status: in_progress", "- status: done", 1);
    let new = parse_plan(done.as_bytes(), &env.plan_path);
    note_status_changes(&env.store, &env.plan_path, &old, &new).unwrap();
    assert_eq!(env.current().via, Via::Plan);
    assert!(env.ran("cargo test", true), "still linked before the write");
    unlink_done_tasks(&env.store, &old, &new).unwrap();
    assert!(!env.ran("cargo test", true), "unlinked after the write");
}

/// Spec §4.2: a completion is written each time a task *becomes* done.
/// Completing a task that is already done writes nothing and keeps its level;
/// evidence sent then is not recorded, and the result says how to record it.
#[test]
fn completing_a_done_task_again_changes_nothing() {
    let env = Env::new();
    env.start();
    env.ran("cargo test", true);
    assert_eq!(
        env.complete(checks(&["cargo test"]), None).unwrap().level,
        TaskLevel::Verified
    );
    let lines = || {
        std::fs::read_to_string(env.evidence_path())
            .unwrap()
            .lines()
            .count()
    };
    assert_eq!(lines(), 1);

    let out = env.complete(None, None).unwrap();
    assert_eq!(out.level, TaskLevel::Verified);
    assert!(out.hints.is_empty(), "{:?}", out.hints);
    assert_eq!(lines(), 1);

    let out = env.complete(checks(&["cargo build"]), None).unwrap();
    assert_eq!(out.level, TaskLevel::Verified);
    assert!(
        out.hints.iter().any(|h| h.contains("start_task")),
        "{:?}",
        out.hints
    );
    assert_eq!(lines(), 1);
    assert_eq!(env.current().checks[0].command, "cargo test");
}
