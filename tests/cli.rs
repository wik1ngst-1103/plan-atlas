use assert_cmd::Command;
use predicates::prelude::*;

fn bin() -> Command {
    Command::cargo_bin("plan-atlas").unwrap()
}

#[test]
fn cli_help_lists_subcommands() {
    bin().arg("--help").assert().success().stdout(
        predicate::str::contains("mcp")
            .and(predicate::str::contains("hook"))
            .and(predicate::str::contains("setup"))
            .and(predicate::str::contains("import")),
    );
}

/// `plan-atlas` with every home pointed into `tmp`.
fn isolated(tmp: &std::path::Path) -> Command {
    let mut c = bin();
    c.env("HOME", tmp.join("home"))
        .env("PLAN_ATLAS_HOME", tmp.join("atlas"))
        .env("CLAUDE_CONFIG_DIR", tmp.join("claude"));
    c
}

#[test]
fn cli_import_path_with_project() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("notes");
    std::fs::create_dir_all(src.join("sub")).unwrap();
    std::fs::write(src.join("a.md"), "# A\n").unwrap();
    std::fs::write(src.join("sub/b.md"), "# B\n").unwrap();
    std::fs::write(src.join("skip.txt"), "x").unwrap();
    isolated(tmp.path())
        .args(["import", src.to_str().unwrap(), "--project", "Side"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Imported 2, skipped 0 (0 unsorted)",
        ));
    assert!(tmp.path().join("atlas/plans/side/a.md").is_file());
    assert!(tmp.path().join("atlas/plans/side/b.md").is_file());
    // Re-run: nothing new.
    isolated(tmp.path())
        .args(["import", src.to_str().unwrap(), "--project", "Side"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Imported 0, skipped 2"));
}

#[test]
fn cli_import_reports_failures_on_stderr() {
    let tmp = tempfile::tempdir().unwrap();
    let missing = tmp.path().join("nope.md");
    isolated(tmp.path())
        .args(["import", missing.to_str().unwrap()])
        .assert()
        .code(1)
        .stdout(predicate::str::contains("1 failed"))
        .stderr(predicate::str::contains("nope.md"));
}

#[test]
fn cli_import_relative_paths_inside_a_repo_use_the_repo_name() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("work/My App");
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    std::fs::create_dir_all(repo.join("docs/plans")).unwrap();
    std::fs::write(repo.join("top.md"), "# Top\n").unwrap();
    std::fs::write(repo.join("docs/plans/inner.md"), "# Inner\n").unwrap();
    isolated(tmp.path())
        .current_dir(&repo)
        .args(["import", "top.md", "docs"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Imported 2, skipped 0 (0 unsorted)",
        ));
    assert!(tmp.path().join("atlas/plans/my-app/top.md").is_file());
    assert!(tmp.path().join("atlas/plans/my-app/inner.md").is_file());
}

#[test]
fn cli_import_without_path_uses_claude_config_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let plans = tmp.path().join("claude/plans");
    std::fs::create_dir_all(&plans).unwrap();
    std::fs::write(plans.join("x.md"), "# X\n").unwrap();
    isolated(tmp.path())
        .arg("import")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Imported 1, skipped 0 (1 unsorted)",
        ));
    assert!(tmp.path().join("atlas/plans/unsorted/x.md").is_file());
}

#[test]
fn cli_version_prints_package_version() {
    bin()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains(env!("CARGO_PKG_VERSION")));
}

/// PLAN_ATLAS_HOME with the structured fixture indexed as PLAN-auth-gateway-001.
fn indexed_home() -> (tempfile::TempDir, plan_atlas::config::Paths) {
    use std::sync::Arc;
    let dir = tempfile::tempdir().unwrap();
    let paths = plan_atlas::config::Paths::from_home(dir.path().to_path_buf());
    paths.ensure().unwrap();
    let proj = paths.plans.join("auth-gateway");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plans/structured.md"),
        proj.join("2026-11-20-jwt.md"),
    )
    .unwrap();
    let tax = Arc::new(plan_atlas::taxonomy::Taxonomy::embedded_default());
    let store = Arc::new(plan_atlas::store::Store::open(&paths.db, tax.clone()).unwrap());
    plan_atlas::index::Indexer::new(paths.clone(), store, tax)
        .full_scan()
        .unwrap();
    (dir, paths)
}

#[test]
fn task_done_accepts_commit_check_and_note_flags() {
    let (dir, paths) = indexed_home();
    bin()
        .args([
            "task",
            "done",
            "PLAN-auth-gateway-001",
            "TASK-003",
            "--commit",
            "deadbeef",
            "--commit",
            "cafe1234",
            "--check",
            "cargo test",
            "--note",
            "by hand",
        ])
        .env("PLAN_ATLAS_HOME", &paths.home)
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout("TASK-003 → done (claimed)\n");
    let file = paths
        .plans
        .join("auth-gateway/evidence/PLAN-auth-gateway-001.jsonl");
    let c = plan_atlas::evidence::read_completions(&file).0["TASK-003"].clone();
    assert_eq!(c.via, plan_atlas::evidence::Via::Cli);
    let shas: Vec<&str> = c.commits.iter().map(|c| c.sha.as_str()).collect();
    assert_eq!(shas, ["deadbeef", "cafe1234"]);
    assert_eq!(c.checks[0].command, "cargo test");
    assert_eq!(c.note.as_deref(), Some("by hand"));
}

#[test]
fn task_done_exits_nonzero_when_refused() {
    use plan_atlas::store::{EventKind, HookEvent, now_ms};
    let (_dir, paths) = indexed_home();
    bin()
        .args(["task", "start", "PLAN-auth-gateway-001", "TASK-003"])
        .env("PLAN_ATLAS_HOME", &paths.home)
        .assert()
        .success();
    let store = plan_atlas::store::Store::open(
        &paths.db,
        std::sync::Arc::new(plan_atlas::taxonomy::Taxonomy::embedded_default()),
    )
    .unwrap();
    store
        .set_session_task("s1", "PLAN-auth-gateway-001", "TASK-003")
        .unwrap();
    store
        .insert_post_tool(&HookEvent {
            at: now_ms(),
            session_id: "s1".into(),
            agent_id: "main".into(),
            role: "main".into(),
            kind: EventKind::PostTool,
            tool: None,
            step: None,
            ok: Some(false),
            cmd_hash: Some(plan_atlas::evidence::verify::cmd_hash("npm test")),
        })
        .unwrap();
    bin()
        .args([
            "task",
            "done",
            "PLAN-auth-gateway-001",
            "TASK-003",
            "--check",
            "npm test",
        ])
        .env("PLAN_ATLAS_HOME", &paths.home)
        .assert()
        .failure()
        .code(1)
        .stdout("")
        .stderr(predicate::str::contains("npm test"));
    let text = std::fs::read_to_string(paths.plans.join("auth-gateway/2026-11-20-jwt.md")).unwrap();
    assert!(
        text.contains("### TASK-003: RBAC middleware\n- status: in_progress\n"),
        "{text}"
    );
}

/// Completion times are written in the machine's local offset (spec §4.2:
/// `"at":"2026-12-03T10:21:44+07:00"`), not in UTC, for every command.
#[test]
fn task_done_records_time_in_local_offset() {
    let (dir, paths) = indexed_home();
    let mut cmd = bin();
    // Unix: pin the zone for the child. Windows ignores TZ; read the machine's.
    #[cfg(unix)]
    let expected = {
        cmd.env("TZ", "Etc/GMT-7");
        "+07:00".to_string()
    };
    #[cfg(not(unix))]
    let expected = {
        let o = time::UtcOffset::current_local_offset().unwrap();
        let (h, m, _) = o.as_hms();
        let sign = if o.is_negative() { '-' } else { '+' };
        format!("{sign}{:02}:{:02}", h.unsigned_abs(), m.unsigned_abs())
    };
    cmd.args(["task", "done", "PLAN-auth-gateway-001", "TASK-003"])
        .env("PLAN_ATLAS_HOME", &paths.home)
        .current_dir(dir.path())
        .assert()
        .success();
    let file = paths
        .plans
        .join("auth-gateway/evidence/PLAN-auth-gateway-001.jsonl");
    let c = plan_atlas::evidence::read_completions(&file).0["TASK-003"].clone();
    assert!(
        c.at.ends_with(&expected),
        "{} should end with {expected}",
        c.at
    );
}

// --- resume (spec-lineage §7.2) ---

/// PLAN_ATLAS_HOME with feature FEAT-shop-001: US1 done (2/2), US2 1/3, one
/// verified commit recorded on TASK-001. Not indexed: `resume` scans.
fn resume_home(open: bool) -> (tempfile::TempDir, plan_atlas::config::Paths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = plan_atlas::config::Paths::from_home(dir.path().join("atlas"));
    paths.ensure().unwrap();
    let f = paths.plans.join("shop/001-reviews");
    std::fs::create_dir_all(&f).unwrap();
    let status = if open { "active" } else { "converged" };
    std::fs::write(
        f.join("spec.md"),
        format!(
            "---\nid: FEAT-shop-001\nproject: shop\nfeature: 001-reviews\ntitle: Reviews\n\
             status: {status}\ncreated: 2026-12-01\ntrack:\n  proposed: []\n  confirmed: true\n---\n\
             # Spec\n\n## Requirements\n- **FR-001**: Post.\n"
        ),
    )
    .unwrap();
    let mut tasks = String::new();
    for (id, st, story) in [
        ("TASK-001", "done", "US1"),
        ("TASK-002", "done", "US1"),
        ("TASK-003", "done", "US2"),
        ("TASK-004", "todo", "US2"),
        ("TASK-005", "todo", "US2"),
    ] {
        tasks.push_str(&format!(
            "### {id}: Do\n- status: {st}\n- story: {story}\n- covers: [FR-001]\n\nBody.\n\n"
        ));
    }
    std::fs::write(
        f.join("plan.md"),
        format!(
            "---\nid: PLAN-shop-001\nproject: shop\ntitle: Reviews plan\nfeature: 001-reviews\n---\n\
             ## 04. Task Breakdown\n\n{tasks}"
        ),
    )
    .unwrap();
    std::fs::create_dir_all(f.join("evidence")).unwrap();
    std::fs::write(
        f.join("evidence/PLAN-shop-001.jsonl"),
        "{\"kind\":\"completion\",\"task\":\"TASK-001\",\"at\":\"2026-12-02T10:00:00+07:00\",\
         \"via\":\"mcp\",\"commits\":[{\"sha\":\"deadbeefdeadbeefdeadbeefdeadbeefdeadbeef\",\
         \"verified\":true}]}\n",
    )
    .unwrap();
    (dir, paths)
}

fn resume_cmd(dir: &std::path::Path, paths: &plan_atlas::config::Paths) -> Command {
    let mut c = bin();
    c.env("PLAN_ATLAS_HOME", &paths.home).current_dir(dir);
    c
}

#[test]
fn resume_prints_position_and_instructions() {
    let (dir, paths) = resume_home(true);
    resume_cmd(dir.path(), &paths)
        .args(["resume", "--project", "shop"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("FEAT-shop-001")
                .and(predicate::str::contains("Group 2/2 · TASK-004 · 3/5 tasks"))
                .and(predicate::str::contains("claimed"))
                .and(predicate::str::contains("1. ")),
        );
}

#[test]
fn resume_json_is_valid_json_with_open_and_instructions() {
    let (dir, paths) = resume_home(true);
    let out = resume_cmd(dir.path(), &paths)
        .args(["resume", "FEAT-shop-001", "--project", "shop", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["open"][0]["id"], "FEAT-shop-001");
    assert_eq!(v["selected"]["progress"]["position"]["task"], "TASK-004");
    assert!(!v["instructions"].as_array().unwrap().is_empty());
}

#[test]
fn resume_outside_a_repository_reports_no_lost_commits_and_exits_zero() {
    let (dir, paths) = resume_home(true);
    let out = resume_cmd(dir.path(), &paths)
        .args(["resume", "--project", "shop", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        v["selected"]["truth_check"]["lost_commits"],
        serde_json::json!([])
    );
}

#[test]
fn resume_with_nothing_open_says_so() {
    let (dir, paths) = resume_home(false);
    resume_cmd(dir.path(), &paths)
        .args(["resume", "--project", "shop"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No open work"));
}
