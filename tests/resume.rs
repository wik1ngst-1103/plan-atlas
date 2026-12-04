//! Resume brief (spec-lineage §7.1): derived from files and evidence only.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use plan_atlas::config::Paths;
use plan_atlas::evidence::{
    CheckEvidence, CheckResult, CommitEvidence, Completion, TaskLevel, Via, append_completion,
    completions_path,
};
use plan_atlas::feature::{FeatureKind, Step};
use plan_atlas::index::Indexer;
use plan_atlas::ops::OpError;
use plan_atlas::resume::{ResumeBrief, WorkKind, build_resume};
use plan_atlas::store::Store;
use plan_atlas::taxonomy::Taxonomy;
use tempfile::TempDir;

struct Env {
    _t: TempDir,
    paths: Paths,
}

impl Env {
    fn new() -> Env {
        let t = tempfile::tempdir().unwrap();
        let paths = Paths::from_home(t.path().to_path_buf());
        paths.ensure().unwrap();
        Env { _t: t, paths }
    }

    fn shop(&self) -> PathBuf {
        self.paths.plans.join("shop")
    }

    fn write(&self, rel: &str, text: &str) -> PathBuf {
        let p = self.shop().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text).unwrap();
        p
    }

    /// A fresh index over the files (no state carried between calls).
    fn store(&self) -> Store {
        store_at(&self.paths, &self.paths.db)
    }

    fn resume(&self, id: Option<&str>) -> Result<ResumeBrief, OpError> {
        build_resume(&self.store(), &self.paths, "shop", id, None)
    }

    /// Feature folder NNN-slug with spec.md (+ plan.md when `tasks` is Some).
    #[allow(clippy::too_many_arguments)]
    fn feature(
        &self,
        n: u32,
        slug: &str,
        kind: &str,
        status: &str,
        created: &str,
        reqs: &[&str],
        changes: &str,
        tasks: Option<&str>,
    ) -> PathBuf {
        let dir = format!("{n:03}-{slug}");
        let mut req_md = String::new();
        for r in reqs {
            req_md.push_str(&format!("- **{r}**: Requirement {r}.\n"));
        }
        self.write(
            &format!("{dir}/spec.md"),
            &format!(
                "---\nid: FEAT-shop-{n:03}\nproject: shop\nfeature: {dir}\ntitle: {slug}\n\
                 kind: {kind}\nstatus: {status}\ncreated: {created}\n\
                 track:\n  proposed: []\n  confirmed: true\n{changes}---\n\
                 # Spec: {slug}\n\n## Requirements\n{req_md}\n## Out of scope\n- x\n"
            ),
        );
        if let Some(tasks) = tasks {
            self.write(
                &format!("{dir}/plan.md"),
                &format!(
                    "---\nid: PLAN-shop-{:03}\nproject: shop\ntitle: {slug} plan\n\
                     feature: {dir}\ncreated: {created}\n---\n## 04. Task Breakdown\n\n{tasks}",
                    n + 100
                ),
            );
        }
        self.shop().join(dir)
    }

    fn fix(&self, id: &str, fixes: &str, created: &str, tasks: &str) -> PathBuf {
        self.write(
            &format!("{id}.md"),
            &format!(
                "---\nid: {id}\nproject: shop\ntitle: Fix {id}\nfixes: [{fixes}]\n\
                 created: {created}\n---\n## 04. Task Breakdown\n\n{tasks}"
            ),
        )
    }
}

fn store_at(paths: &Paths, db: &Path) -> Store {
    let mut paths = paths.clone();
    paths.db = db.to_path_buf();
    let tax = Arc::new(Taxonomy::embedded_default());
    let store = Arc::new(Store::open(&paths.db, tax.clone()).unwrap());
    Indexer::new(paths, store.clone(), tax).full_scan().unwrap();
    Arc::try_unwrap(store).ok().unwrap()
}

/// `### TASK-00n` blocks: (id, status, story, depends_on, covers).
/// (id, status, story, depends_on, covers).
type TaskRow<'a> = (
    &'a str,
    &'a str,
    Option<&'a str>,
    &'a [&'a str],
    &'a [&'a str],
);

fn tasks(list: &[TaskRow]) -> String {
    let mut md = String::new();
    for (id, status, story, deps, covers) in list {
        md.push_str(&format!(
            "### {id}: Do {id}\n- complexity: 2\n- status: {status}\n"
        ));
        if let Some(s) = story {
            md.push_str(&format!("- story: {s}\n"));
        }
        if !deps.is_empty() {
            md.push_str(&format!("- depends_on: [{}]\n", deps.join(", ")));
        }
        if !covers.is_empty() {
            md.push_str(&format!("- covers: [{}]\n", covers.join(", ")));
        }
        md.push_str("\nBody.\n\n");
    }
    md
}

fn simple(list: &[(&str, &str)]) -> String {
    let v: Vec<TaskRow> = list
        .iter()
        .map(|(i, s)| (*i, *s, None, &[][..], &[][..]))
        .collect();
    tasks(&v)
}

fn complete(plan_path: &Path, plan_id: &str, c: Completion) {
    append_completion(&completions_path(plan_path, plan_id), &c).unwrap();
}

fn done_with(task: &str, at: &str, pass: bool, note: Option<&str>) -> Completion {
    Completion {
        task: task.into(),
        at: at.into(),
        via: Via::Mcp,
        covers: vec![],
        commits: vec![],
        checks: if pass {
            vec![CheckEvidence {
                command: "cargo test".into(),
                result: CheckResult::Pass,
                observed_at: Some(at.into()),
            }]
        } else {
            vec![]
        },
        edits_observed: 0,
        note: note.map(Into::into),
    }
}

fn feature_plan_path(dir: &Path) -> PathBuf {
    dir.join("plan.md")
}

const T1: &str = "2026-12-01T10:00:00+07:00";
const T2: &str = "2026-12-02T10:00:00+07:00";
const T3: &str = "2026-12-03T10:00:00+07:00";
const T4: &str = "2026-12-04T10:00:00+07:00";

/// One open feature (001) with a two-task plan.
fn one_feature(env: &Env) -> PathBuf {
    env.feature(
        1,
        "reviews",
        "feature",
        "active",
        "2026-11-20",
        &["FR-001"],
        "",
        Some(&simple(&[("TASK-001", "done"), ("TASK-002", "todo")])),
    )
}

#[test]
fn lists_open_work_most_recent_first() {
    let env = Env::new();
    let f1 = one_feature(&env);
    complete(
        &feature_plan_path(&f1),
        "PLAN-shop-101",
        done_with("TASK-001", T4, true, None),
    );
    env.feature(
        2,
        "bump-axum",
        "small",
        "active",
        "2026-12-02",
        &["FR-001"],
        "",
        Some(&simple(&[("TASK-001", "todo")])),
    );
    env.feature(
        3,
        "search",
        "feature",
        "converged",
        "2026-12-03",
        &["FR-001"],
        "",
        None,
    );
    env.feature(
        4,
        "cart",
        "feature",
        "converged",
        "2026-11-01",
        &["FR-001"],
        "",
        None,
    );
    env.fix(
        "PLAN-shop-050",
        "FEAT-shop-004/FR-001",
        "2026-12-01",
        &simple(&[("TASK-001", "todo")]),
    );

    let b = env.resume(None).unwrap();
    assert_eq!(b.project, "shop");
    let ids: Vec<&str> = b.open.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, ["FEAT-shop-001", "FEAT-shop-002", "PLAN-shop-050"]);
    let kinds: Vec<WorkKind> = b.open.iter().map(|o| o.kind).collect();
    assert_eq!(kinds, [WorkKind::Feature, WorkKind::Small, WorkKind::Fix]);
    assert_eq!(b.open[0].last_activity.as_deref(), Some(T4));
    assert_eq!((b.open[0].done, b.open[0].total), (1, 2));
    assert_eq!(b.open[1].last_activity.as_deref(), Some("2026-12-02"));
    assert_eq!(b.open[2].step, None);
    assert!(b.selected.is_none());
}

#[test]
fn single_open_item_is_selected_automatically() {
    let env = Env::new();
    one_feature(&env);
    let b = env.resume(None).unwrap();
    assert_eq!(b.open.len(), 1);
    let s = b.selected.expect("selected");
    assert_eq!(s.id, "FEAT-shop-001");
    assert_eq!(s.kind, WorkKind::Feature);
    let spec = s.spec.unwrap();
    assert_eq!(spec.feature_id, "FEAT-shop-001");
    assert_eq!(spec.kind, FeatureKind::Feature);
    assert!(spec.path.ends_with("spec.md"), "{}", spec.path);
    assert!(b.instructions.iter().any(|i| i.contains("get_feature")));
}

#[test]
fn several_open_items_select_none_and_say_to_ask() {
    let env = Env::new();
    one_feature(&env);
    env.feature(
        2,
        "x",
        "small",
        "active",
        "2026-12-02",
        &["FR-001"],
        "",
        None,
    );
    let b = env.resume(None).unwrap();
    assert_eq!(b.open.len(), 2);
    assert!(b.selected.is_none());
    assert!(b.instructions[0].contains("which"), "{:?}", b.instructions);
}

#[test]
fn position_reports_group_and_first_open_task() {
    let env = Env::new();
    let t = tasks(&[
        ("TASK-001", "done", Some("US1"), &[], &[]),
        ("TASK-002", "done", Some("US1"), &[], &[]),
        ("TASK-003", "done", Some("US2"), &[], &[]),
        ("TASK-004", "todo", Some("US2"), &[], &[]),
        ("TASK-005", "todo", Some("US2"), &[], &[]),
    ]);
    env.feature(
        1,
        "r",
        "feature",
        "active",
        "2026-12-01",
        &["FR-001"],
        "",
        Some(&t),
    );
    let s = env.resume(Some("FEAT-shop-001")).unwrap().selected.unwrap();
    let p = &s.progress;
    assert_eq!((p.done, p.total), (3, 5));
    let groups: Vec<(&str, u32, u32)> = p
        .groups
        .iter()
        .map(|g| (g.label.as_str(), g.done, g.total))
        .collect();
    assert_eq!(groups, [("US1", 2, 2), ("US2", 1, 3)]);
    let pos = p.position.as_ref().unwrap();
    assert_eq!(
        (pos.group_index, pos.group_count, pos.task.as_str()),
        (2, 2, "TASK-004")
    );
}

#[test]
fn plan_without_stories_has_one_group() {
    let env = Env::new();
    one_feature(&env);
    let s = env.resume(Some("FEAT-shop-001")).unwrap().selected.unwrap();
    assert_eq!(s.progress.groups.len(), 1);
    assert_eq!(s.progress.groups[0].label, "—");
    assert_eq!(
        (s.progress.groups[0].done, s.progress.groups[0].total),
        (1, 2)
    );
    let pos = s.progress.position.unwrap();
    assert_eq!(
        (pos.group_index, pos.group_count, pos.task.as_str()),
        (1, 1, "TASK-002")
    );
    assert_eq!(s.step, Some(Step::Implement));
}

#[test]
fn next_lists_only_tasks_whose_dependencies_are_done() {
    let env = Env::new();
    let t = tasks(&[
        ("TASK-001", "done", None, &[], &[]),
        ("TASK-002", "in_progress", None, &[], &[]),
        ("TASK-003", "todo", None, &["TASK-001"], &[]),
        ("TASK-004", "todo", None, &["TASK-002"], &[]),
        ("TASK-005", "todo", None, &[], &[]),
    ]);
    env.feature(
        1,
        "r",
        "feature",
        "active",
        "2026-12-01",
        &["FR-001"],
        "",
        Some(&t),
    );
    let b = env.resume(Some("FEAT-shop-001")).unwrap();
    let s = b.selected.unwrap();
    assert_eq!(s.next, ["TASK-003", "TASK-005"]);
    assert_eq!(s.in_progress.len(), 1);
    assert_eq!(s.in_progress[0].task, "TASK-002");
    assert_eq!(s.in_progress[0].handoff_doc, None);
    assert!(b.instructions.iter().any(|i| i.contains("TASK-002")));
}

#[test]
fn unknown_dependency_and_cycles_never_block_the_brief() {
    let env = Env::new();
    let t = tasks(&[
        ("TASK-001", "todo", None, &["TASK-404"], &[]),
        ("TASK-002", "todo", None, &["TASK-003"], &[]),
        ("TASK-003", "todo", None, &["TASK-002"], &[]),
        ("TASK-004", "todo", None, &[], &[]),
    ]);
    env.feature(
        1,
        "r",
        "feature",
        "active",
        "2026-12-01",
        &["FR-001"],
        "",
        Some(&t),
    );
    let s = env.resume(Some("FEAT-shop-001")).unwrap().selected.unwrap();
    assert_eq!(s.next, ["TASK-004"]);
}

#[test]
fn last_done_has_three_newest_with_levels() {
    let env = Env::new();
    let t = simple(&[
        ("TASK-001", "done"),
        ("TASK-002", "done"),
        ("TASK-003", "done"),
        ("TASK-004", "done"),
        ("TASK-005", "todo"),
    ]);
    let dir = env.feature(
        1,
        "r",
        "feature",
        "active",
        "2026-12-01",
        &["FR-001"],
        "",
        Some(&t),
    );
    let p = feature_plan_path(&dir);
    complete(&p, "PLAN-shop-101", done_with("TASK-001", T1, true, None));
    complete(
        &p,
        "PLAN-shop-101",
        done_with("TASK-002", T4, false, Some("no check")),
    );
    complete(&p, "PLAN-shop-101", done_with("TASK-003", T3, true, None));
    complete(&p, "PLAN-shop-101", done_with("TASK-004", T2, true, None));
    // A completion of a task no longer done is not listed.
    complete(
        &p,
        "PLAN-shop-101",
        done_with("TASK-005", "2026-12-05T10:00:00+07:00", true, None),
    );
    let s = env.resume(Some("FEAT-shop-001")).unwrap().selected.unwrap();
    let got: Vec<(&str, &str, TaskLevel)> = s
        .last_done
        .iter()
        .map(|d| (d.task.as_str(), d.at.as_str(), d.level))
        .collect();
    assert_eq!(
        got,
        [
            ("TASK-002", T4, TaskLevel::Claimed),
            ("TASK-003", T3, TaskLevel::Verified),
            ("TASK-004", T2, TaskLevel::Verified),
        ]
    );
    assert_eq!(s.last_done[0].note.as_deref(), Some("no check"));
}

#[test]
fn handoff_note_is_returned_as_a_path() {
    let env = Env::new();
    let t = simple(&[("TASK-001", "in_progress")]);
    env.feature(
        1,
        "r",
        "feature",
        "active",
        "2026-12-01",
        &["FR-001"],
        "",
        Some(&t),
    );
    env.write(
        "001-r/docs/handoff-TASK-001.md",
        "---\ntask: TASK-001\n---\n# Handoff\nDid half.\n",
    );
    let b = env.resume(Some("FEAT-shop-001")).unwrap();
    let s = b.selected.unwrap();
    assert_eq!(
        s.in_progress[0].handoff_doc.as_deref(),
        Some("docs/handoff-TASK-001.md")
    );
    let line = b
        .instructions
        .iter()
        .find(|i| i.contains("handoff"))
        .unwrap();
    assert!(line.contains("not verified"), "{line}");
}

#[test]
fn truth_check_lists_claimed_done() {
    let env = Env::new();
    let t = simple(&[
        ("TASK-001", "done"),
        ("TASK-002", "done"),
        ("TASK-003", "done"),
    ]);
    let dir = env.feature(
        1,
        "r",
        "feature",
        "active",
        "2026-12-01",
        &["FR-001"],
        "",
        Some(&t),
    );
    let p = feature_plan_path(&dir);
    complete(&p, "PLAN-shop-101", done_with("TASK-001", T1, true, None));
    complete(&p, "PLAN-shop-101", done_with("TASK-002", T2, false, None));
    // TASK-003 has no completion at all: claimed.
    let b = env.resume(Some("FEAT-shop-001")).unwrap();
    let tc = &b.selected.as_ref().unwrap().truth_check;
    assert_eq!(tc.claimed_done, ["TASK-002", "TASK-003"]);
    for t in ["TASK-002", "TASK-003"] {
        assert!(
            b.instructions
                .iter()
                .any(|i| i.contains(t) && i.contains("evidence")),
            "{t}: {:?}",
            b.instructions
        );
    }
    // No next and every task done → converge.
    assert!(b.instructions.iter().any(|i| i.contains("converge")));
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn repo_with_commit() -> (TempDir, String, String) {
    let r = tempfile::tempdir().unwrap();
    let d = r.path();
    git(d, &["init", "-q"]);
    std::fs::write(d.join("a.txt"), "a").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-q", "-m", "a"]);
    std::fs::write(d.join("b.txt"), "b").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-q", "-m", "b"]);
    let kept = git(d, &["rev-parse", "HEAD~1"]);
    let lost = git(d, &["rev-parse", "HEAD"]);
    (r, kept, lost)
}

/// The `repo` a completion records for a commit, exactly as `complete_task` does.
fn recorded_repo(dir: &Path, sha: &str) -> String {
    let k = plan_atlas::evidence::verify::verify_commit(dir, sha);
    assert!(k.verified);
    k.repo.unwrap()
}

/// Commits recorded verified in `repo` (the top level `verify_commit` stores).
fn with_commits(task: &str, at: &str, repo: Option<&str>, shas: &[&str]) -> Completion {
    let mut c = done_with(task, at, false, None);
    c.commits = shas
        .iter()
        .map(|s| CommitEvidence {
            sha: s.to_string(),
            verified: true,
            repo: repo.map(str::to_string),
            files: vec![],
        })
        .collect();
    c
}

#[test]
fn lost_commit_is_reported() {
    let env = Env::new();
    let (repo, kept, lost) = repo_with_commit();
    let t = simple(&[("TASK-001", "done"), ("TASK-002", "done")]);
    let dir = env.feature(
        1,
        "r",
        "feature",
        "active",
        "2026-12-01",
        &["FR-001"],
        "",
        Some(&t),
    );
    let p = feature_plan_path(&dir);
    let top = recorded_repo(repo.path(), &kept);
    let top = Some(top.as_str());
    complete(
        &p,
        "PLAN-shop-101",
        with_commits("TASK-001", T1, top, &[&kept]),
    );
    complete(
        &p,
        "PLAN-shop-101",
        with_commits("TASK-002", T2, top, &[&lost]),
    );
    git(repo.path(), &["reset", "-q", "--hard", "HEAD~1"]);
    git(repo.path(), &["reflog", "expire", "--expire=now", "--all"]);
    git(repo.path(), &["gc", "-q", "--prune=now"]);
    let b = build_resume(
        &env.store(),
        &env.paths,
        "shop",
        Some("FEAT-shop-001"),
        Some(repo.path()),
    )
    .unwrap();
    let lc = &b.selected.unwrap().truth_check.lost_commits;
    assert_eq!(lc.len(), 1);
    assert_eq!(
        (lc[0].task.as_str(), lc[0].sha.as_str()),
        ("TASK-002", lost.as_str())
    );
    assert!(b.instructions.iter().any(|i| i.contains("re-verify")));
}

#[test]
fn no_cwd_means_no_lost_commits() {
    let env = Env::new();
    let t = simple(&[("TASK-001", "done")]);
    let dir = env.feature(
        1,
        "r",
        "feature",
        "active",
        "2026-12-01",
        &["FR-001"],
        "",
        Some(&t),
    );
    complete(
        &feature_plan_path(&dir),
        "PLAN-shop-101",
        with_commits(
            "TASK-001",
            T1,
            None,
            &["deadbeefdeadbeefdeadbeefdeadbeefdeadbeef"],
        ),
    );
    let s = env.resume(Some("FEAT-shop-001")).unwrap().selected.unwrap();
    assert!(s.truth_check.lost_commits.is_empty());
}

/// Review I-2: resume run from a different repository (or a git-managed home)
/// must not call every commit lost; only the repository that recorded a
/// commit can say it is gone.
#[test]
fn commits_of_another_repository_are_not_checked() {
    let env = Env::new();
    let (repo, kept, _) = repo_with_commit();
    let top = recorded_repo(repo.path(), &kept);
    let t = simple(&[("TASK-001", "done"), ("TASK-002", "done")]);
    let dir = env.feature(
        1,
        "r",
        "feature",
        "active",
        "2026-12-01",
        &["FR-001"],
        "",
        Some(&t),
    );
    let p = feature_plan_path(&dir);
    complete(
        &p,
        "PLAN-shop-101",
        with_commits("TASK-001", T1, Some(&top), &[&kept]),
    );
    // Recorded with no repository (older records): nothing to check against.
    complete(
        &p,
        "PLAN-shop-101",
        with_commits("TASK-002", T2, None, &[&kept]),
    );
    let other = tempfile::tempdir().unwrap();
    git(other.path(), &["init", "-q"]);
    let b = build_resume(
        &env.store(),
        &env.paths,
        "shop",
        Some("FEAT-shop-001"),
        Some(other.path()),
    )
    .unwrap();
    assert!(b.selected.unwrap().truth_check.lost_commits.is_empty());
    assert!(!b.instructions.iter().any(|i| i.contains("re-verify")));
}

fn change(at: &str, reason: &str) -> String {
    format!("  - at: '{at}'\n    reason: {reason}\n    changed: [FR-001]\n")
}

#[test]
fn spec_change_after_last_completion_is_flagged() {
    let env = Env::new();
    let changes = format!("changes:\n{}{}", change(T1, "old"), change(T3, "new limit"));
    let t = simple(&[("TASK-001", "done"), ("TASK-002", "todo")]);
    let dir = env.feature(
        1,
        "r",
        "feature",
        "active",
        "2026-12-01",
        &["FR-001"],
        &changes,
        Some(&t),
    );
    complete(
        &feature_plan_path(&dir),
        "PLAN-shop-101",
        done_with("TASK-001", T2, true, None),
    );
    let b = env.resume(Some("FEAT-shop-001")).unwrap();
    let s = b.selected.unwrap();
    assert!(s.truth_check.spec_changed);
    let since = &s.spec.unwrap().changes_since;
    assert_eq!(since.len(), 1);
    assert_eq!(since[0].reason, "new limit");
    assert!(b.instructions.iter().any(|i| i.contains("changed")));

    // No completion at all: any change counts.
    let env = Env::new();
    let changes = format!("changes:\n{}", change(T1, "old"));
    env.feature(
        1,
        "r",
        "feature",
        "active",
        "2026-12-01",
        &["FR-001"],
        &changes,
        Some(&t),
    );
    let s = env.resume(Some("FEAT-shop-001")).unwrap().selected.unwrap();
    assert!(s.truth_check.spec_changed);
    assert_eq!(s.spec.unwrap().changes_since.len(), 1);
}

#[test]
fn fix_plan_brief_points_at_the_target_spec() {
    let env = Env::new();
    env.feature(
        3,
        "reviews",
        "feature",
        "converged",
        "2026-12-01",
        &["FR-001", "FR-002", "FR-003"],
        "",
        Some(&tasks(&[(
            "TASK-001",
            "done",
            None,
            &[],
            &["FR-001", "FR-002", "FR-003"],
        )])),
    );
    env.fix(
        "PLAN-shop-050",
        "FEAT-shop-003/FR-002",
        "2026-12-03",
        &simple(&[("TASK-001", "done"), ("TASK-002", "todo")]),
    );
    let b = env.resume(Some("PLAN-shop-050")).unwrap();
    let s = b.selected.unwrap();
    assert_eq!(s.kind, WorkKind::Fix);
    assert_eq!(s.step, None);
    assert_eq!(s.spec.as_ref().unwrap().feature_id, "FEAT-shop-003");
    assert_eq!((s.progress.done, s.progress.total), (1, 2));
    assert_eq!(s.next, ["TASK-002"]);
    let o = &s.truth_check.open_requirements;
    // Only FR-002 is counted: it is planned (its fix is open).
    let total = o.uncovered + o.planned + o.claimed + o.implemented + o.verified;
    assert_eq!(total, 1);
    assert_eq!(o.planned, 1);
    assert!(
        b.instructions
            .iter()
            .any(|i| i.contains("get_feature") && i.contains("FEAT-shop-003"))
    );
}

#[test]
fn fix_plan_whose_feature_is_gone_is_still_listed() {
    let env = Env::new();
    one_feature(&env);
    env.fix(
        "PLAN-shop-050",
        "FEAT-shop-009/FR-001",
        "2026-12-03",
        &simple(&[("TASK-001", "todo")]),
    );
    let b = env.resume(None).unwrap();
    assert!(
        b.open
            .iter()
            .any(|o| o.id == "PLAN-shop-050" && o.kind == WorkKind::Fix)
    );
    match env.resume(Some("PLAN-shop-050")) {
        Err(OpError::NotFound(m)) => assert!(m.contains("FEAT-shop-009"), "{m}"),
        other => panic!("expected NotFound, got {other:?}"),
    }
}

#[test]
fn unknown_id_is_not_found() {
    let env = Env::new();
    one_feature(&env);
    for id in ["FEAT-shop-404", "PLAN-shop-404"] {
        assert!(
            matches!(env.resume(Some(id)), Err(OpError::NotFound(_))),
            "{id}"
        );
    }
    // A project with no open work.
    let env = Env::new();
    let b = env.resume(None).unwrap();
    assert!(b.open.is_empty() && b.selected.is_none());
}

#[test]
fn brief_is_the_same_after_deleting_the_database() {
    let env = Env::new();
    let dir = one_feature(&env);
    complete(
        &feature_plan_path(&dir),
        "PLAN-shop-101",
        done_with("TASK-001", T2, false, None),
    );
    env.fix(
        "PLAN-shop-050",
        "FEAT-shop-001/FR-001",
        "2026-12-03",
        &simple(&[("TASK-001", "todo")]),
    );
    let before = env.resume(Some("FEAT-shop-001")).unwrap();
    let list_before = env.resume(None).unwrap();
    std::fs::remove_file(&env.paths.db).unwrap();
    let other = env.paths.home.join("fresh.db");
    let store = store_at(&env.paths, &other);
    let after = build_resume(&store, &env.paths, "shop", Some("FEAT-shop-001"), None).unwrap();
    let list_after = build_resume(&store, &env.paths, "shop", None, None).unwrap();
    assert_eq!(before, after);
    assert_eq!(list_before, list_after);
}

#[test]
fn feature_with_an_open_fix_is_not_listed_twice() {
    let env = Env::new();
    one_feature(&env);
    env.fix(
        "PLAN-shop-050",
        "FEAT-shop-001/FR-001",
        "2026-12-03",
        &simple(&[("TASK-001", "todo")]),
    );
    let b = env.resume(None).unwrap();
    let ids: Vec<&str> = b.open.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, ["PLAN-shop-050"]);
    let b = env.resume(Some("FEAT-shop-001")).unwrap();
    assert_eq!(b.selected.unwrap().open_fixes, ["PLAN-shop-050"]);
    assert!(
        b.instructions
            .iter()
            .any(|i| i.contains("PLAN-shop-050") && i.contains("first"))
    );
}

#[test]
fn feature_reappears_once_its_fix_is_done() {
    let env = Env::new();
    env.feature(
        1,
        "reviews",
        "feature",
        "active",
        "2026-12-01",
        &["FR-001"],
        "",
        Some(&tasks(&[("TASK-001", "done", None, &[], &["FR-001"])])),
    );
    env.fix(
        "PLAN-shop-050",
        "FEAT-shop-001/FR-001",
        "2026-12-03",
        &simple(&[("TASK-001", "done")]),
    );
    let b = env.resume(None).unwrap();
    let ids: Vec<&str> = b.open.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, ["FEAT-shop-001"]);
    let s = b.selected.as_ref().unwrap();
    assert!(s.open_fixes.is_empty());
    assert!(s.next.is_empty());
    assert!(
        b.instructions.iter().any(|i| i.contains("converge")),
        "{:?}",
        b.instructions
    );
}

#[test]
fn unlinked_plan_is_resumable_by_id_but_not_listed() {
    let env = Env::new();
    env.write(
        "old-plan.md",
        &format!(
            "---\nid: PLAN-shop-007\nproject: shop\ntitle: Old\n---\n## 04. Task Breakdown\n\n{}",
            simple(&[("TASK-001", "done"), ("TASK-002", "todo")])
        ),
    );
    let b = env.resume(None).unwrap();
    assert!(b.open.is_empty());
    let b = env.resume(Some("PLAN-shop-007")).unwrap();
    let s = b.selected.unwrap();
    assert_eq!(s.kind, WorkKind::Unlinked);
    assert!(s.spec.is_none());
    assert_eq!(s.step, None);
    assert_eq!(s.next, ["TASK-002"]);
    let o = &s.truth_check.open_requirements;
    assert_eq!(
        o.uncovered + o.planned + o.claimed + o.implemented + o.verified,
        0
    );
    assert!(!b.instructions.iter().any(|i| i.contains("get_feature")));
}
