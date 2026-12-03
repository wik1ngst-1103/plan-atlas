use std::path::PathBuf;

use plan_atlas::feature::{
    Checklist, ChecklistItem, ConvergeRound, Derived, Doc, FeatureMeta, FeatureStatus, OptStep,
    Spec, Step, StepFlag, StepState, StepView, Track, derive, tasks_hash,
};
use plan_atlas::plan::model::{Plan, Task, TaskStatus};

fn spec(track: Track, converge: Vec<(u32, u32)>) -> Spec {
    Spec {
        meta: FeatureMeta {
            id: "FEAT-shop-001".into(),
            project: "shop".into(),
            feature: "001-reviews".into(),
            title: "Reviews".into(),
            kind: Default::default(),
            status: FeatureStatus::Active,
            created: None,
            track,
            converge: converge
                .into_iter()
                .map(|(round, gaps)| ConvergeRound {
                    round,
                    gaps,
                    unverified: 0,
                    at: "2026-12-02".into(),
                })
                .collect(),
            changes: vec![],
        },
        stories: vec![],
        requirements: vec![],
        needs_clarification: 0,
        has_clarifications: false,
        sections: vec![],
        warnings: vec![],
    }
}

fn confirmed(proposed: Vec<OptStep>) -> Track {
    Track {
        proposed,
        reasons: [("analyze".to_string(), "small feature".to_string())].into(),
        confirmed: true,
        confirmed_at: Some("2026-12-02".into()),
    }
}

fn task(id: &str, status: TaskStatus, converge: Option<u32>) -> Task {
    Task {
        id: id.into(),
        name: format!("Task {id}"),
        complexity: None,
        model: None,
        effort: None,
        depends_on: vec![],
        status,
        tags: vec![],
        story: None,
        covers: vec![],
        converge,
        gap: None,
        body_md: String::new(),
    }
}

fn plan(tasks: Vec<Task>) -> Plan {
    Plan {
        id: "PLAN-1".into(),
        project: "shop".into(),
        title: "Plan".into(),
        tags: vec![],
        related: vec![],
        created: None,
        feature: Some("001-reviews".into()),
        fixes: vec![],
        sections: vec![],
        tasks,
        structured: true,
        source_path: PathBuf::from("plan.md"),
        content_hash: String::new(),
        warnings: vec![],
    }
}

fn checklist(domain: &str, ticks: &[bool]) -> Checklist {
    Checklist {
        domain: domain.into(),
        title: domain.into(),
        items: ticks
            .iter()
            .enumerate()
            .map(|(i, &checked)| ChecklistItem {
                id: format!("CHK{:03}", i + 1),
                text: "x".into(),
                checked,
                refs: vec![],
            })
            .collect(),
    }
}

fn analysis(hash: Option<String>) -> Doc {
    Doc {
        path: "analysis.md".into(),
        title: "Analysis".into(),
        task: None,
        step: Some(Step::Analyze),
        tasks_hash: hash,
        sections: vec![],
    }
}

fn view(d: &Derived, step: Step) -> &StepView {
    d.steps.iter().find(|v| v.step == step).unwrap()
}

use TaskStatus::{Done, InProgress, Todo};

#[test]
fn fresh_spec_unconfirmed() {
    let mut track = Track::default();
    track
        .reasons
        .insert("clarify".into(), "spec is clear".into());
    let d = derive(&spec(track, vec![]), None, &[], &[]);
    let order: Vec<Step> = d.steps.iter().map(|v| v.step).collect();
    assert_eq!(
        order,
        vec![
            Step::Specify,
            Step::Clarify,
            Step::Plan,
            Step::Checklist,
            Step::Tasks,
            Step::Analyze,
            Step::Implement,
            Step::Converge
        ]
    );
    assert_eq!(view(&d, Step::Specify).state, StepState::Active);
    assert_eq!(d.current, Some(Step::Specify));
    for s in [Step::Clarify, Step::Checklist, Step::Analyze] {
        let v = view(&d, s);
        assert_eq!(v.state, StepState::Skipped);
        assert!(!v.enabled);
    }
    assert_eq!(
        view(&d, Step::Clarify).reason.as_deref(),
        Some("spec is clear")
    );
    assert_eq!(view(&d, Step::Plan).state, StepState::Todo);
    assert!(view(&d, Step::Plan).enabled);
    assert!(view(&d, Step::Specify).flags.is_empty());
}

#[test]
fn short_track_mid_implement() {
    let p = plan(vec![
        task("TASK-001", Done, None),
        task("TASK-002", Todo, None),
        task("TASK-003", Todo, None),
    ]);
    let d = derive(&spec(confirmed(vec![]), vec![]), Some(&p), &[], &[]);
    assert_eq!(view(&d, Step::Specify).state, StepState::Done);
    assert_eq!(view(&d, Step::Plan).state, StepState::Done);
    assert_eq!(view(&d, Step::Tasks).state, StepState::Done);
    assert_eq!(view(&d, Step::Implement).state, StepState::Active);
    assert_eq!(view(&d, Step::Converge).state, StepState::Todo);
    assert_eq!(d.current, Some(Step::Implement));
    assert_eq!(
        view(&d, Step::Analyze).reason.as_deref(),
        Some("small feature")
    );
    assert!(d.gate_open);
}

#[test]
fn implement_active_on_in_progress_task() {
    let p = plan(vec![task("TASK-001", InProgress, None)]);
    let d = derive(&spec(confirmed(vec![]), vec![]), Some(&p), &[], &[]);
    assert_eq!(view(&d, Step::Implement).state, StepState::Active);
    assert_eq!(d.current, Some(Step::Implement));
}

#[test]
fn checklist_enabled_none_written() {
    let d = derive(
        &spec(confirmed(vec![OptStep::Checklist]), vec![]),
        None,
        &[],
        &[],
    );
    let v = view(&d, Step::Checklist);
    assert!(v.enabled);
    assert_eq!(v.state, StepState::Todo);
    assert_eq!(d.current, Some(Step::Plan));
}

#[test]
fn checklist_unticked_while_implementing() {
    let p = plan(vec![
        task("TASK-001", Done, None),
        task("TASK-002", Todo, None),
    ]);
    let cls = [checklist("security", &[true, false])];
    let d = derive(
        &spec(confirmed(vec![OptStep::Checklist]), vec![]),
        Some(&p),
        &cls,
        &[],
    );
    assert_eq!(d.current, Some(Step::Implement));
    let v = view(&d, Step::Checklist);
    assert_eq!(v.state, StepState::Active);
    assert_eq!(v.flags, vec![StepFlag::ChecklistPending]);
    assert!(!d.gate_open);
}

#[test]
fn clarify_open_while_planning() {
    let mut s = spec(confirmed(vec![OptStep::Clarify]), vec![]);
    s.has_clarifications = true;
    s.needs_clarification = 2;
    let p = plan(vec![task("TASK-001", Todo, None)]);
    let d = derive(&s, Some(&p), &[], &[]);
    let v = view(&d, Step::Clarify);
    assert_eq!(v.state, StepState::Active);
    assert_eq!(v.flags, vec![StepFlag::ClarifyPending]);
    assert_eq!(d.current, Some(Step::Implement));

    s.needs_clarification = 0;
    let d = derive(&s, Some(&p), &[], &[]);
    assert_eq!(view(&d, Step::Clarify).state, StepState::Done);
    assert!(view(&d, Step::Clarify).flags.is_empty());
}

#[test]
fn requirements_checklist_ignored_by_step_but_counts_for_gate() {
    let p = plan(vec![
        task("TASK-001", Done, None),
        task("TASK-002", Todo, None),
    ]);
    let cls = [
        checklist("requirements", &[true, false]),
        checklist("api", &[true, true]),
    ];
    let d = derive(
        &spec(confirmed(vec![OptStep::Checklist]), vec![]),
        Some(&p),
        &cls,
        &[],
    );
    let v = view(&d, Step::Checklist);
    assert_eq!(v.state, StepState::Done);
    assert!(v.flags.is_empty());
    assert!(!d.gate_open);

    // Only requirements.md written → checklist step still "not started".
    let only_req = [checklist("requirements", &[true])];
    let d = derive(
        &spec(confirmed(vec![OptStep::Checklist]), vec![]),
        Some(&p),
        &only_req,
        &[],
    );
    assert_eq!(view(&d, Step::Checklist).state, StepState::Todo);
    assert!(d.gate_open);
}

#[test]
fn analysis_stale_after_task_added() {
    let p1 = plan(vec![task("TASK-001", Todo, None)]);
    let h1 = tasks_hash(&p1);
    let s = spec(confirmed(vec![OptStep::Analyze]), vec![]);

    let fresh = derive(&s, Some(&p1), &[], &[analysis(Some(h1.clone()))]);
    assert_eq!(view(&fresh, Step::Analyze).state, StepState::Done);
    assert!(view(&fresh, Step::Analyze).flags.is_empty());

    let mut p2 = p1.clone();
    p2.tasks.push(task("TASK-002", Todo, None));
    let d = derive(&s, Some(&p2), &[], &[analysis(Some(h1.clone()))]);
    let v = view(&d, Step::Analyze);
    assert_eq!(v.state, StepState::Done);
    assert_eq!(v.flags, vec![StepFlag::AnalysisStale]);

    let mut p3 = p1.clone();
    p3.tasks[0].status = Done;
    assert_eq!(tasks_hash(&p3), h1);
    assert_eq!(h1.len(), 64);
}

#[test]
fn analyze_enabled_without_doc_is_todo() {
    let p = plan(vec![task("TASK-001", Todo, None)]);
    let d = derive(
        &spec(confirmed(vec![OptStep::Analyze]), vec![]),
        Some(&p),
        &[],
        &[],
    );
    assert_eq!(view(&d, Step::Analyze).state, StepState::Todo);
    assert_eq!(d.current, Some(Step::Analyze));
}

#[test]
fn converge_gaps_sends_back_to_implement() {
    let p = plan(vec![
        task("TASK-001", Done, None),
        task("TASK-002", Done, None),
        task("TASK-003", Todo, Some(1)),
        task("TASK-004", Todo, Some(1)),
    ]);
    let d = derive(&spec(confirmed(vec![]), vec![(1, 4)]), Some(&p), &[], &[]);
    assert_eq!(view(&d, Step::Implement).state, StepState::Active);
    assert_eq!(view(&d, Step::Converge).state, StepState::Active);
    assert_eq!(d.current, Some(Step::Implement));
}

#[test]
fn converged() {
    let p = plan(vec![
        task("TASK-001", Done, None),
        task("TASK-002", Done, Some(1)),
    ]);
    let d = derive(
        &spec(confirmed(vec![]), vec![(1, 1), (2, 0)]),
        Some(&p),
        &[],
        &[],
    );
    assert_eq!(view(&d, Step::Implement).state, StepState::Done);
    assert_eq!(view(&d, Step::Converge).state, StepState::Done);
    assert_eq!(d.current, Some(Step::Converge));
}

#[test]
fn reproposal_keeps_specify_done() {
    let mut track = confirmed(vec![OptStep::Analyze]);
    track.confirmed = false;
    let d = derive(&spec(track, vec![]), None, &[], &[]);
    let v = view(&d, Step::Specify);
    assert_eq!(v.state, StepState::Done);
    assert_eq!(v.flags, vec![StepFlag::ProposalPending]);
    assert_eq!(d.current, Some(Step::Plan));
}

#[test]
fn all_tasks_done_no_rounds() {
    let p = plan(vec![
        task("TASK-001", Done, None),
        task("TASK-002", Done, None),
    ]);
    let d = derive(&spec(confirmed(vec![]), vec![]), Some(&p), &[], &[]);
    assert_eq!(view(&d, Step::Implement).state, StepState::Done);
    assert_eq!(view(&d, Step::Converge).state, StepState::Todo);
    assert_eq!(d.current, Some(Step::Converge));
}

#[test]
fn empty_domain_checklist_is_not_ticked() {
    let p = plan(vec![task("TASK-001", Todo, None)]);
    let track = confirmed(vec![OptStep::Checklist]);
    let cls = [checklist("security", &[])];
    let d = derive(&spec(track.clone(), vec![]), Some(&p), &cls, &[]);
    assert_eq!(view(&d, Step::Checklist).state, StepState::Todo);
    assert!(!d.gate_open);

    // A ticked checklist next to an empty one: not done, gate closed.
    let cls = [checklist("security", &[]), checklist("api", &[true])];
    let d = derive(&spec(track, vec![]), Some(&p), &cls, &[]);
    assert_ne!(view(&d, Step::Checklist).state, StepState::Done);
    assert!(!d.gate_open);
}

#[test]
fn converge_step_flags_evidence_pending() {
    let p = plan(vec![task("TASK-001", Done, None)]);
    let mut sp = spec(confirmed(vec![]), vec![(1, 0)]);
    sp.meta.converge[0].unverified = 2;
    let d = derive(&sp, Some(&p), &[], &[]);
    let v = view(&d, Step::Converge);
    assert_eq!(v.state, StepState::Active);
    assert_eq!(v.flags, vec![StepFlag::EvidencePending]);
    assert_eq!(d.current, Some(Step::Converge));

    // gaps > 0: active, no evidence flag.
    let mut sp = spec(confirmed(vec![]), vec![(1, 3)]);
    sp.meta.converge[0].unverified = 2;
    let d = derive(&sp, Some(&p), &[], &[]);
    assert_eq!(view(&d, Step::Converge).state, StepState::Active);
    assert!(view(&d, Step::Converge).flags.is_empty());
}

#[test]
fn old_round_without_unverified_is_done() {
    let md = "---\nid: FEAT-shop-001\nproject: shop\nfeature: 001-reviews\ntitle: Reviews\nstatus: converged\nconverge:\n  - { round: 1, gaps: 0, at: 2026-12-01 }\n---\n# Reviews\n\n## Requirements\n- **FR-001**: A.\n";
    let sp =
        plan_atlas::feature::parse_spec(md.as_bytes(), std::path::Path::new("/k/shop/001-reviews"));
    assert!(sp.warnings.is_empty(), "{:?}", sp.warnings);
    assert_eq!(sp.meta.converge[0].unverified, 0);
    assert_eq!(sp.meta.status, FeatureStatus::Converged);
    let p = plan(vec![task("TASK-001", Done, None)]);
    let d = derive(&sp, Some(&p), &[], &[]);
    assert_eq!(view(&d, Step::Converge).state, StepState::Done);
}

#[test]
fn small_spec_starts_at_implement() {
    let t = tempfile::tempdir().unwrap();
    let paths = plan_atlas::config::Paths::from_home(t.path().to_path_buf());
    paths.ensure().unwrap();
    let tax = plan_atlas::taxonomy::Taxonomy::embedded_default();
    let store =
        plan_atlas::store::Store::open(&paths.db, std::sync::Arc::new(tax.clone())).unwrap();
    let f = plan_atlas::feature::ops::create_feature_op(
        &store,
        &tax,
        &paths,
        "shop",
        "Bump axum",
        None,
        "# Spec: Bump axum\n\n## Requirements\n- **FR-001**: Builds.\n\n## Out of scope\n- None.\n",
        None,
        plan_atlas::feature::FeatureKind::Small,
        "2026-12-04",
    )
    .unwrap();
    let state = |s: Step| f.derived.steps.iter().find(|v| v.step == s).unwrap().state;
    for s in [Step::Specify, Step::Plan, Step::Tasks] {
        assert_eq!(state(s), StepState::Done, "{s:?}");
    }
    for s in [Step::Clarify, Step::Checklist, Step::Analyze] {
        assert_eq!(state(s), StepState::Skipped, "{s:?}");
    }
    assert_eq!(f.derived.current, Some(Step::Implement));
}
