use std::path::Path;

use plan_atlas::evidence::{
    CheckEvidence, CheckResult, CommitEvidence, Completion, Confirmation, TaskLevel, Via,
    append_completion, append_confirmation, completions_path, confirmations_path, read_completions,
    read_confirmed, task_level,
};

fn completion(task: &str, at: &str) -> Completion {
    Completion {
        task: task.into(),
        at: at.into(),
        via: Via::Mcp,
        covers: vec!["FR-001".into()],
        commits: vec![],
        checks: vec![],
        edits_observed: 0,
        note: None,
    }
}

fn confirmation(req: &str, confirmed: bool) -> Confirmation {
    Confirmation {
        requirement: req.into(),
        confirmed,
        at: "2026-12-03T11:02:10+07:00".into(),
    }
}

#[test]
fn completion_round_trips_as_one_json_line() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("evidence").join("PLAN-shop-012.jsonl");
    let c = completion("TASK-004", "2026-12-03T10:21:44+07:00");
    append_completion(&path, &c).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(text.lines().count(), 1);
    assert!(text.ends_with('\n'));
    assert!(text.starts_with(r#"{"type":"completion""#), "{text}");
    let (map, warnings) = read_completions(&path);
    assert!(warnings.is_empty());
    assert_eq!(map.get("TASK-004"), Some(&c));
}

#[test]
fn latest_completion_per_task_wins() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("evidence/p.jsonl");
    append_completion(&path, &completion("TASK-001", "first")).unwrap();
    append_completion(&path, &completion("TASK-002", "other")).unwrap();
    append_completion(&path, &completion("TASK-001", "second")).unwrap();
    let (map, _) = read_completions(&path);
    assert_eq!(map["TASK-001"].at, "second");
    assert_eq!(map["TASK-002"].at, "other");
}

#[test]
fn missing_file_is_empty_without_warning() {
    let dir = tempfile::tempdir().unwrap();
    let (map, warnings) = read_completions(&dir.path().join("evidence/none.jsonl"));
    assert!(map.is_empty());
    assert!(warnings.is_empty());
    let (set, warnings) = read_confirmed(&dir.path().join("evidence/confirmations.jsonl"));
    assert!(set.is_empty());
    assert!(warnings.is_empty());
}

#[test]
fn bad_lines_are_skipped_with_one_warning() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("evidence/p.jsonl");
    append_completion(&path, &completion("TASK-001", "a")).unwrap();
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("{\"type\":\"completion\",\"task\":\"TA\n");
    text.push_str("{\"type\":\"weird\"}\n");
    std::fs::write(&path, text).unwrap();
    append_completion(&path, &completion("TASK-002", "b")).unwrap();
    let (map, warnings) = read_completions(&path);
    assert_eq!(map.len(), 2);
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].code, "invalid_evidence");
}

#[test]
fn latest_confirmation_wins() {
    let dir = tempfile::tempdir().unwrap();
    let path = confirmations_path(dir.path());
    append_confirmation(&path, &confirmation("SC-001", true)).unwrap();
    append_confirmation(&path, &confirmation("SC-001", false)).unwrap();
    append_confirmation(&path, &confirmation("FR-002", true)).unwrap();
    let (set, warnings) = read_confirmed(&path);
    assert!(warnings.is_empty());
    assert_eq!(
        set.into_iter().collect::<Vec<_>>(),
        vec!["FR-002".to_string()]
    );
}

#[test]
fn paths_follow_spec() {
    assert_eq!(
        completions_path(Path::new("/k/shop/003-x/plan.md"), "PLAN-shop-012"),
        Path::new("/k/shop/003-x/evidence/PLAN-shop-012.jsonl")
    );
    assert_eq!(
        confirmations_path(Path::new("/k/shop/003-x")),
        Path::new("/k/shop/003-x/evidence/confirmations.jsonl")
    );
}

#[test]
fn task_level_table() {
    assert_eq!(task_level(None), TaskLevel::Claimed);
    let empty = completion("TASK-001", "a");
    assert_eq!(task_level(Some(&empty)), TaskLevel::Claimed);

    let mut declared = empty.clone();
    declared.commits.push(CommitEvidence {
        sha: "deadbeef".into(),
        verified: false,
        repo: None,
        files: vec![],
    });
    declared.checks.push(CheckEvidence {
        command: "yarn lint".into(),
        result: CheckResult::Unobserved,
        observed_at: None,
    });
    assert_eq!(task_level(Some(&declared)), TaskLevel::Claimed);

    let mut commit = empty.clone();
    commit.commits.push(CommitEvidence {
        sha: "a".repeat(40),
        verified: true,
        repo: Some("/r".into()),
        files: vec!["a.rs".into()],
    });
    assert_eq!(task_level(Some(&commit)), TaskLevel::Implemented);

    let mut edits = empty.clone();
    edits.edits_observed = 3;
    assert_eq!(task_level(Some(&edits)), TaskLevel::Implemented);

    let mut pass = empty.clone();
    pass.checks.push(CheckEvidence {
        command: "cargo test".into(),
        result: CheckResult::Pass,
        observed_at: Some("t".into()),
    });
    assert_eq!(task_level(Some(&pass)), TaskLevel::Verified);
    assert!(TaskLevel::Claimed < TaskLevel::Implemented);
    assert!(TaskLevel::Implemented < TaskLevel::Verified);
}
