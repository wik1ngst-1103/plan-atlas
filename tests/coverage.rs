//! Requirement states derived from evidence (spec §5.1, §5.2, §5.3, §4.2).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use plan_atlas::evidence::{CheckEvidence, CheckResult, CommitEvidence, Completion, Via};
use plan_atlas::feature::coverage::{Coverage, FixPlan, ReqState, derive_coverage};
use plan_atlas::feature::parse_spec;
use plan_atlas::plan::{Plan, parse_plan};

fn spec(ids: &[&str]) -> plan_atlas::feature::Spec {
    let mut md = String::from("# Feature Specification: X\n\n## Requirements\n");
    for id in ids {
        md.push_str(&format!("- **{id}**: Requirement {id}.\n"));
    }
    parse_spec(md.as_bytes(), Path::new("/k/shop/001-x"))
}

/// Tasks as (id, status, covers).
fn plan(tasks: &[(&str, &str, &[&str])]) -> Plan {
    let mut md = String::from(
        "---\nid: PLAN-shop-001\nproject: shop\ntitle: P\n---\n## 04. Task Breakdown\n\n",
    );
    for (id, status, covers) in tasks {
        md.push_str(&format!("### {id}: Task {id}\n- status: {status}\n"));
        if !covers.is_empty() {
            md.push_str(&format!("- covers: [{}]\n", covers.join(", ")));
        }
        md.push_str("\nBody.\n\n");
    }
    let p = parse_plan(md.as_bytes(), Path::new("/k/shop/001-x/plan.md"));
    assert_eq!(p.tasks.len(), tasks.len(), "{:?}", p.warnings);
    p
}

fn completion(task: &str, covers: &[&str]) -> Completion {
    Completion {
        task: task.into(),
        at: "2026-12-03T10:00:00+07:00".into(),
        via: Via::Mcp,
        covers: covers.iter().map(|s| s.to_string()).collect(),
        commits: vec![],
        checks: vec![],
        edits_observed: 0,
        note: None,
    }
}

fn passing(task: &str, covers: &[&str]) -> Completion {
    let mut c = completion(task, covers);
    c.checks.push(CheckEvidence {
        command: "cargo test".into(),
        result: CheckResult::Pass,
        observed_at: Some("2026-12-03T09:59:00+07:00".into()),
    });
    c
}

fn committed(task: &str, covers: &[&str]) -> Completion {
    let mut c = completion(task, covers);
    c.commits.push(CommitEvidence {
        sha: "a".repeat(40),
        verified: true,
        repo: Some("/r".into()),
        files: vec!["a.rs".into()],
    });
    c
}

fn evidence(list: Vec<Completion>) -> BTreeMap<String, Completion> {
    list.into_iter().map(|c| (c.task.clone(), c)).collect()
}

fn none() -> BTreeSet<String> {
    BTreeSet::new()
}

fn state(cov: &Coverage, id: &str) -> ReqState {
    cov.requirements.iter().find(|r| r.id == id).unwrap().state
}

/// The Evidence derivation without fix plans or spec changes.
fn derive(
    spec: &plan_atlas::feature::Spec,
    plan: Option<&Plan>,
    ev: &BTreeMap<String, Completion>,
    confirmed: &BTreeSet<String>,
) -> Coverage {
    derive_coverage(spec, plan, ev, confirmed, &[], &BTreeMap::new())
}

#[test]
fn no_covering_task_is_uncovered() {
    let p = plan(&[("TASK-001", "done", &["FR-002"])]);
    let cov = derive(
        &spec(&["FR-001", "FR-002"]),
        Some(&p),
        &evidence(vec![]),
        &none(),
    );
    assert_eq!(state(&cov, "FR-001"), ReqState::Uncovered);
    assert!(cov.requirements[0].tasks.is_empty());
}

#[test]
fn open_covering_task_is_planned() {
    let p = plan(&[
        ("TASK-001", "done", &["FR-001"]),
        ("TASK-002", "in_progress", &["FR-001"]),
    ]);
    let ev = evidence(vec![passing("TASK-001", &["FR-001"])]);
    let cov = derive(&spec(&["FR-001"]), Some(&p), &ev, &none());
    assert_eq!(state(&cov, "FR-001"), ReqState::Planned);
    assert_eq!(cov.requirements[0].tasks, ["TASK-001", "TASK-002"]);
}

#[test]
fn done_without_evidence_is_claimed() {
    let p = plan(&[("TASK-001", "done", &["FR-001"])]);
    let cov = derive(&spec(&["FR-001"]), Some(&p), &evidence(vec![]), &none());
    assert_eq!(state(&cov, "FR-001"), ReqState::Claimed);
    let ev = evidence(vec![completion("TASK-001", &["FR-001"])]);
    let cov = derive(&spec(&["FR-001"]), Some(&p), &ev, &none());
    assert_eq!(state(&cov, "FR-001"), ReqState::Claimed);
}

#[test]
fn done_with_verified_commit_is_implemented() {
    let p = plan(&[("TASK-001", "done", &["FR-001"])]);
    let ev = evidence(vec![committed("TASK-001", &["FR-001"])]);
    let cov = derive(&spec(&["FR-001"]), Some(&p), &ev, &none());
    assert_eq!(state(&cov, "FR-001"), ReqState::Implemented);
}

#[test]
fn done_with_passing_check_is_verified() {
    let p = plan(&[("TASK-001", "done", &["FR-001"])]);
    let ev = evidence(vec![passing("TASK-001", &["FR-001"])]);
    let cov = derive(&spec(&["FR-001"]), Some(&p), &ev, &none());
    assert_eq!(state(&cov, "FR-001"), ReqState::Verified);
    assert!(!cov.requirements[0].confirmed);
}

#[test]
fn lowest_task_level_decides() {
    let p = plan(&[
        ("TASK-001", "done", &["FR-001"]),
        ("TASK-002", "done", &["FR-001"]),
        ("TASK-003", "done", &["FR-001"]),
    ]);
    let s = spec(&["FR-001"]);
    let mut list = vec![
        passing("TASK-001", &["FR-001"]),
        committed("TASK-002", &["FR-001"]),
        passing("TASK-003", &["FR-001"]),
    ];
    let cov = derive(&s, Some(&p), &evidence(list.clone()), &none());
    assert_eq!(state(&cov, "FR-001"), ReqState::Implemented);
    list[2] = completion("TASK-003", &["FR-001"]);
    let cov = derive(&s, Some(&p), &evidence(list), &none());
    assert_eq!(state(&cov, "FR-001"), ReqState::Claimed);
}

#[test]
fn confirmation_beats_every_state() {
    let s = spec(&["FR-001", "FR-002"]);
    let p = plan(&[("TASK-001", "todo", &["FR-002"])]);
    let confirmed: BTreeSet<String> = ["FR-001".to_string(), "FR-002".to_string()].into();
    let cov = derive(&s, Some(&p), &evidence(vec![]), &confirmed);
    for id in ["FR-001", "FR-002"] {
        let r = cov.requirements.iter().find(|r| r.id == id).unwrap();
        assert_eq!(r.state, ReqState::Verified, "{id}");
        assert!(r.confirmed, "{id}");
    }
    let cov = derive(&s, None, &evidence(vec![]), &confirmed);
    assert_eq!(state(&cov, "FR-001"), ReqState::Verified);
}

#[test]
fn revoked_confirmation_falls_back_to_evidence() {
    // `read_confirmed` already applied the revocation: the id is not in the set.
    let p = plan(&[("TASK-001", "done", &["FR-001"])]);
    let ev = evidence(vec![committed("TASK-001", &["FR-001"])]);
    let cov = derive(&spec(&["FR-001"]), Some(&p), &ev, &none());
    assert_eq!(state(&cov, "FR-001"), ReqState::Implemented);
    assert!(!cov.requirements[0].confirmed);
}

#[test]
fn covers_added_after_completion_is_claimed() {
    let p = plan(&[("TASK-001", "done", &["FR-001", "FR-002"])]);
    let ev = evidence(vec![passing("TASK-001", &["FR-001"])]);
    let cov = derive(&spec(&["FR-001", "FR-002"]), Some(&p), &ev, &none());
    assert_eq!(state(&cov, "FR-001"), ReqState::Verified);
    assert_eq!(state(&cov, "FR-002"), ReqState::Claimed);
}

#[test]
fn completion_of_a_reopened_task_is_ignored() {
    let p = plan(&[("TASK-001", "todo", &["FR-001"])]);
    let ev = evidence(vec![passing("TASK-001", &["FR-001"])]);
    let cov = derive(&spec(&["FR-001"]), Some(&p), &ev, &none());
    assert_eq!(state(&cov, "FR-001"), ReqState::Planned);
}

#[test]
fn unknown_requirement_ids_are_ignored() {
    let p = plan(&[("TASK-001", "done", &["FR-999", "FR-001"])]);
    let ev = evidence(vec![passing("TASK-001", &["FR-999", "FR-001"])]);
    let cov = derive(&spec(&["FR-001"]), Some(&p), &ev, &none());
    assert_eq!(cov.requirements.len(), 1);
    assert!(cov.requirements.iter().all(|r| r.id != "FR-999"));
    assert_eq!(state(&cov, "FR-001"), ReqState::Verified);
}

#[test]
fn feature_without_plan_is_all_uncovered() {
    let cov = derive(
        &spec(&["FR-001", "SC-001"]),
        None,
        &evidence(vec![]),
        &none(),
    );
    assert_eq!(cov.requirements.len(), 2);
    assert!(
        cov.requirements
            .iter()
            .all(|r| r.state == ReqState::Uncovered)
    );
    assert_eq!(cov.counts.uncovered, 2);
    assert_eq!(cov.unverified(), 2);
}

#[test]
fn counts_and_unverified_add_up() {
    let s = spec(&["FR-001", "FR-002", "FR-003", "FR-004", "SC-001"]);
    let p = plan(&[
        ("TASK-001", "todo", &["FR-002"]),
        ("TASK-002", "done", &["FR-003"]),
        ("TASK-003", "done", &["FR-004"]),
        ("TASK-004", "done", &["SC-001"]),
    ]);
    let ev = evidence(vec![
        committed("TASK-003", &["FR-004"]),
        passing("TASK-004", &["SC-001"]),
    ]);
    let cov = derive(&s, Some(&p), &ev, &none());
    let order: Vec<&str> = cov.requirements.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(order, ["FR-001", "FR-002", "FR-003", "FR-004", "SC-001"]);
    let c = &cov.counts;
    assert_eq!(
        (c.uncovered, c.planned, c.claimed, c.implemented, c.verified),
        (1, 1, 1, 1, 1)
    );
    assert_eq!(cov.unverified(), 4);
}

// --- fix plans (spec-lineage §5.2) ---

/// A fix plan `id` fixing `fixes`, tasks as (id, status, covers).
fn fix_plan(id: &str, fixes: &[&str], tasks: &[(&str, &str, &[&str])]) -> Plan {
    let mut md = format!(
        "---
id: {id}
project: shop
title: Fix
fixes: [{}]
---
## 04. Task Breakdown

",
        fixes.join(", ")
    );
    for (tid, status, covers) in tasks {
        md.push_str(&format!(
            "### {tid}: Fix {tid}
- status: {status}
"
        ));
        if !covers.is_empty() {
            md.push_str(&format!(
                "- covers: [{}]
",
                covers.join(", ")
            ));
        }
        md.push_str(
            "
Body.

",
        );
    }
    let p = parse_plan(md.as_bytes(), Path::new("/k/shop/fix.md"));
    assert_eq!(p.tasks.len(), tasks.len(), "{:?}", p.warnings);
    p
}

const FIX: &str = "PLAN-shop-021";

/// Main plan: TASK-001 done covering FR-001 with a passing check (Verified).
fn verified_main() -> (Plan, BTreeMap<String, Completion>) {
    (
        plan(&[("TASK-001", "done", &["FR-001"])]),
        evidence(vec![passing("TASK-001", &["FR-001"])]),
    )
}

fn with_fixes(
    main: &Plan,
    main_ev: &BTreeMap<String, Completion>,
    confirmed: &BTreeSet<String>,
    fixes: &[(&Plan, &BTreeMap<String, Completion>)],
    ids: &[&str],
) -> Coverage {
    let fp: Vec<FixPlan<'_>> = fixes
        .iter()
        .map(|(plan, completions)| FixPlan { plan, completions })
        .collect();
    derive_coverage(
        &spec(ids),
        Some(main),
        main_ev,
        confirmed,
        &fp,
        &BTreeMap::new(),
    )
}

#[test]
fn open_fix_task_makes_a_verified_requirement_planned() {
    let (main, ev) = verified_main();
    assert_eq!(
        state(
            &derive(&spec(&["FR-001"]), Some(&main), &ev, &none()),
            "FR-001"
        ),
        ReqState::Verified
    );
    let fix = fix_plan(FIX, &["FEAT-shop-001/FR-001"], &[("TASK-001", "todo", &[])]);
    let cov = with_fixes(
        &main,
        &ev,
        &none(),
        &[(&fix, &evidence(vec![]))],
        &["FR-001"],
    );
    assert_eq!(state(&cov, "FR-001"), ReqState::Planned);
}

#[test]
fn fix_done_without_evidence_is_claimed() {
    let (main, ev) = verified_main();
    let fix = fix_plan(FIX, &["FEAT-shop-001/FR-001"], &[("TASK-001", "done", &[])]);
    let cov = with_fixes(
        &main,
        &ev,
        &none(),
        &[(&fix, &evidence(vec![]))],
        &["FR-001"],
    );
    assert_eq!(state(&cov, "FR-001"), ReqState::Claimed);
}

#[test]
fn fix_done_with_passing_check_restores_verified() {
    let (main, ev) = verified_main();
    let fix = fix_plan(FIX, &["FEAT-shop-001/FR-001"], &[("TASK-001", "done", &[])]);
    let fix_ev = evidence(vec![passing("TASK-001", &[])]);
    let cov = with_fixes(&main, &ev, &none(), &[(&fix, &fix_ev)], &["FR-001"]);
    assert_eq!(state(&cov, "FR-001"), ReqState::Verified);
}

#[test]
fn every_fix_task_covers_every_fixed_requirement() {
    let (main, ev) = verified_main();
    let fix = fix_plan(
        FIX,
        &["FEAT-shop-001/FR-001"],
        &[("TASK-001", "done", &["FR-009"])],
    );
    let fix_ev = evidence(vec![passing("TASK-001", &["FR-009"])]);
    let cov = with_fixes(
        &main,
        &ev,
        &none(),
        &[(&fix, &fix_ev)],
        &["FR-001", "FR-009"],
    );
    let fr1 = cov.requirements.iter().find(|r| r.id == "FR-001").unwrap();
    assert_eq!(fr1.state, ReqState::Verified);
    assert!(fr1.tasks.contains(&format!("{FIX}/TASK-001")));
    let fr9 = cov.requirements.iter().find(|r| r.id == "FR-009").unwrap();
    assert_eq!(fr9.state, ReqState::Uncovered);
    assert!(fr9.tasks.is_empty() && fr9.fix_plans.is_empty());
}

#[test]
fn open_fix_plan_beats_human_confirmation() {
    let (main, ev) = verified_main();
    let confirmed: BTreeSet<String> = ["FR-001".to_string()].into();
    let fix = fix_plan(
        FIX,
        &["FEAT-shop-001/FR-001"],
        &[("TASK-001", "in_progress", &[])],
    );
    let cov = with_fixes(
        &main,
        &ev,
        &confirmed,
        &[(&fix, &evidence(vec![]))],
        &["FR-001"],
    );
    assert_eq!(state(&cov, "FR-001"), ReqState::Planned);
    assert!(cov.requirements[0].confirmed);
}

#[test]
fn fix_plan_without_tasks_is_open() {
    let (main, ev) = verified_main();
    let fix = fix_plan(FIX, &["FEAT-shop-001/FR-001"], &[]);
    let cov = with_fixes(
        &main,
        &ev,
        &none(),
        &[(&fix, &evidence(vec![]))],
        &["FR-001"],
    );
    assert_eq!(state(&cov, "FR-001"), ReqState::Planned);
}

#[test]
fn all_fix_tasks_must_be_verified_to_restore_verified() {
    let (main, ev) = verified_main();
    let fix = fix_plan(
        FIX,
        &["FEAT-shop-001/FR-001"],
        &[("TASK-001", "done", &[]), ("TASK-002", "done", &[])],
    );
    let fix_ev = evidence(vec![passing("TASK-001", &[])]);
    let cov = with_fixes(&main, &ev, &none(), &[(&fix, &fix_ev)], &["FR-001"]);
    assert_eq!(state(&cov, "FR-001"), ReqState::Claimed);
}

#[test]
fn fix_plan_ids_are_listed_on_the_requirement() {
    let (main, ev) = verified_main();
    let fix = fix_plan(FIX, &["FEAT-shop-001/FR-001"], &[("TASK-001", "done", &[])]);
    let cov = with_fixes(
        &main,
        &ev,
        &none(),
        &[(&fix, &evidence(vec![]))],
        &["FR-001", "FR-002"],
    );
    let r = &cov.requirements[0];
    assert_eq!(r.fix_plans, ["PLAN-shop-021"]);
    assert!(
        r.tasks.contains(&"PLAN-shop-021/TASK-001".to_string()),
        "{:?}",
        r.tasks
    );
    assert!(r.tasks.contains(&"TASK-001".to_string()));
    assert!(cov.requirements[1].fix_plans.is_empty());
}

#[test]
fn requirement_without_fix_plans_is_unchanged() {
    let main = plan(&[
        ("TASK-001", "done", &["FR-001"]),
        ("TASK-002", "done", &["FR-002"]),
    ]);
    let ev = evidence(vec![
        passing("TASK-001", &["FR-001"]),
        committed("TASK-002", &["FR-002"]),
    ]);
    let fix = fix_plan(FIX, &["FEAT-shop-001/FR-001"], &[("TASK-001", "todo", &[])]);
    let with = with_fixes(
        &main,
        &ev,
        &none(),
        &[(&fix, &evidence(vec![]))],
        &["FR-001", "FR-002"],
    );
    let without = derive(&spec(&["FR-001", "FR-002"]), Some(&main), &ev, &none());
    assert_eq!(with.requirements[1], without.requirements[1]);
    assert_eq!(state(&with, "FR-002"), ReqState::Implemented);
}

// --- spec changes (spec-lineage §6) ---

#[test]
fn evidence_older_than_the_change_is_not_counted() {
    let (main, ev) = verified_main(); // completion at 2026-12-03T10:00:00+07:00
    let changed: BTreeMap<String, String> = [(
        "FR-001".to_string(),
        "2026-12-03T05:00:00+01:00".to_string(),
    )]
    .into();
    let cov = derive_coverage(&spec(&["FR-001"]), Some(&main), &ev, &none(), &[], &changed);
    assert_eq!(state(&cov, "FR-001"), ReqState::Claimed);
    assert_eq!(
        cov.requirements[0].changed_at.as_deref(),
        Some("2026-12-03T05:00:00+01:00")
    );
    // A fix plan's evidence is held to the same rule.
    let fix = fix_plan(FIX, &["FEAT-shop-001/FR-001"], &[("TASK-001", "done", &[])]);
    let fix_ev = evidence(vec![passing("TASK-001", &[])]);
    let fp = [FixPlan {
        plan: &fix,
        completions: &fix_ev,
    }];
    let cov = derive_coverage(&spec(&["FR-001"]), Some(&main), &ev, &none(), &fp, &changed);
    assert_eq!(state(&cov, "FR-001"), ReqState::Claimed);
}

#[test]
fn evidence_newer_than_the_change_counts() {
    let (main, ev) = verified_main();
    // Same instant as the completion counts ("không sớm hơn").
    for at in ["2026-12-03T09:00:00+07:00", "2026-12-03T03:00:00+00:00"] {
        let changed: BTreeMap<String, String> = [("FR-001".to_string(), at.to_string())].into();
        let cov = derive_coverage(&spec(&["FR-001"]), Some(&main), &ev, &none(), &[], &changed);
        assert_eq!(state(&cov, "FR-001"), ReqState::Verified, "{at}");
        assert_eq!(cov.requirements[0].changed_at.as_deref(), Some(at));
    }
    let cov = derive(&spec(&["FR-001"]), Some(&main), &ev, &none());
    assert_eq!(cov.requirements[0].changed_at, None);
}

#[test]
fn change_later_in_the_same_second_drops_the_evidence() {
    let (main, ev) = verified_main(); // completion at 2026-12-03T10:00:00+07:00
    let changed: BTreeMap<String, String> = [(
        "FR-001".to_string(),
        "2026-12-03T10:00:00.500+07:00".to_string(),
    )]
    .into();
    let cov = derive_coverage(&spec(&["FR-001"]), Some(&main), &ev, &none(), &[], &changed);
    assert_eq!(state(&cov, "FR-001"), ReqState::Claimed);
}
