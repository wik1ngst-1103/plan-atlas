use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use plan_atlas::config::Paths;
use plan_atlas::feature::ops::{
    create_feature_op, get_constitution_op, record_converge_op, set_checklist_item_op,
    set_track_op, update_constitution_op, update_spec_op, write_checklist_op, write_doc_op,
};
use plan_atlas::feature::{Feature, FeatureStatus, OptStep, Step, tasks_hash};
use plan_atlas::ops::OpError;
use plan_atlas::plan::parse_plan;
use plan_atlas::store::Store;
use plan_atlas::taxonomy::Taxonomy;
use tempfile::TempDir;

const TODAY: &str = "2026-12-02";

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

Body.
";

struct Env {
    _dir: TempDir,
    paths: Paths,
    store: Store,
    tax: Taxonomy,
}

impl Env {
    fn new() -> Env {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::from_home(dir.path().to_path_buf());
        paths.ensure().unwrap();
        let tax = Taxonomy::embedded_default();
        let store = Store::open(&paths.db, Arc::new(tax.clone())).unwrap();
        Env {
            _dir: dir,
            paths,
            store,
            tax,
        }
    }

    fn create(&self, title: &str) -> Feature {
        create_feature_op(
            &self.store,
            &self.tax,
            &self.paths,
            "shop",
            title,
            None,
            SPEC,
            Some("# Requirements\n- [ ] CHK001 No implementation details\n"),
            plan_atlas::feature::FeatureKind::Feature,
            TODAY,
        )
        .unwrap()
    }
}

/// Confirm requirements by hand, as the Coverage tab does (spec §4.1).
fn confirm(f: &Feature, ids: &[&str], confirmed: bool) {
    for id in ids {
        plan_atlas::evidence::append_confirmation(
            &plan_atlas::evidence::confirmations_path(&f.dir),
            &plan_atlas::evidence::Confirmation {
                requirement: id.to_string(),
                confirmed,
                at: "2026-12-03T11:00:00+07:00".into(),
            },
        )
        .unwrap();
    }
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn create_feature_numbers_sequentially() {
    let env = Env::new();
    let a = env.create("Product reviews for the shop");
    let b = env.create("Wishlist");
    assert_eq!(a.meta.feature, "001-product-reviews-for-the");
    assert_eq!(a.meta.id, "FEAT-shop-001");
    assert_eq!(a.meta.status, FeatureStatus::Draft);
    assert_eq!(a.meta.created.as_deref(), Some(TODAY));
    assert_eq!(b.meta.feature, "002-wishlist");
    assert_eq!(b.meta.id, "FEAT-shop-002");
    let dir = env.paths.plans.join("shop/001-product-reviews-for-the");
    assert!(dir.join("spec.md").is_file());
    assert_eq!(a.checklists.len(), 1);
    assert_eq!(a.checklists[0].domain, "requirements");
    assert_eq!(a.checklists[0].items[0].id, "CHK001");
    assert_eq!(env.store.get_feature("FEAT-shop-002").unwrap().unwrap(), b);
}

#[test]
fn update_spec_keeps_track() {
    let env = Env::new();
    let f = env.create("Reviews");
    let id = &f.meta.id;
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    let reasons = BTreeMap::from([("clarify".to_string(), "2 open".to_string())]);
    set_track_op(s, t, p, id, vec![OptStep::Clarify], reasons, true, TODAY).unwrap();
    confirm(&f, &["FR-001"], true);
    let c = record_converge_op(s, t, p, id, 0, "2026-12-03").unwrap();
    assert_eq!(c.meta.status, FeatureStatus::Converged);

    // Claude sends a body with its own (stale) frontmatter.
    let md = "---\ntitle: Reviews v2\ntrack: {proposed: []}\nstatus: draft\n---\n# Reviews\n\nNew body.\n";
    let out = update_spec_op(s, t, p, id, md, None).unwrap();
    assert_eq!(out.meta.title, "Reviews v2");
    assert_eq!(out.meta.track.proposed, vec![OptStep::Clarify]);
    assert!(out.meta.track.confirmed);
    assert_eq!(out.meta.track.confirmed_at.as_deref(), Some(TODAY));
    assert_eq!(out.meta.converge.len(), 1);
    assert_eq!(out.meta.created.as_deref(), Some(TODAY));
    // Converged → Active because the body changed.
    assert_eq!(out.meta.status, FeatureStatus::Active);
    assert!(read(&out.dir.join("spec.md")).contains("New body."));

    // Same body again on an active spec: status stays.
    let same = update_spec_op(s, t, p, id, md, None).unwrap();
    assert_eq!(same.meta.status, FeatureStatus::Active);
}

#[test]
fn update_spec_same_body_keeps_converged() {
    let env = Env::new();
    let f = env.create("Reviews");
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    confirm(&f, &["FR-001"], true);
    record_converge_op(s, t, p, &f.meta.id, 0, TODAY).unwrap();
    let out = update_spec_op(s, t, p, &f.meta.id, SPEC, None).unwrap();
    assert_eq!(out.meta.status, FeatureStatus::Converged);
}

#[test]
fn set_track_reproposal_keeps_confirmed_at() {
    let env = Env::new();
    let f = env.create("Reviews");
    let id = &f.meta.id;
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    let first = set_track_op(s, t, p, id, vec![], BTreeMap::new(), false, TODAY).unwrap();
    assert_eq!(first.meta.track.confirmed_at, None);
    let ok = set_track_op(
        s,
        t,
        p,
        id,
        vec![OptStep::Checklist],
        BTreeMap::new(),
        true,
        TODAY,
    )
    .unwrap();
    assert_eq!(ok.meta.track.confirmed_at.as_deref(), Some(TODAY));

    let reasons = BTreeMap::from([("analyze".to_string(), "18 tasks".to_string())]);
    let again = set_track_op(
        s,
        t,
        p,
        id,
        vec![OptStep::Checklist, OptStep::Analyze],
        reasons.clone(),
        false,
        "2026-12-05",
    )
    .unwrap();
    assert!(!again.meta.track.confirmed);
    assert_eq!(again.meta.track.confirmed_at.as_deref(), Some(TODAY));
    assert_eq!(
        again.meta.track.proposed,
        vec![OptStep::Checklist, OptStep::Analyze]
    );
    assert_eq!(again.meta.track.reasons, reasons);

    // Confirming again keeps the first confirmation date.
    let re = set_track_op(
        s,
        t,
        p,
        id,
        vec![OptStep::Analyze],
        reasons,
        true,
        "2026-12-06",
    )
    .unwrap();
    assert_eq!(re.meta.track.confirmed_at.as_deref(), Some(TODAY));
    // Body untouched.
    assert!(read(&re.dir.join("spec.md")).ends_with(SPEC));
}

#[test]
fn write_doc_rejects_bad_paths() {
    let env = Env::new();
    let f = env.create("Reviews");
    for bad in [
        "../plan.md",
        "/etc/x.md",
        "docs/../spec.md",
        "docs/a.txt",
        "plan.md",
        "spec.md",
        "checklists/security.md",
        "docs/sub/a.md",
        "docs/.hidden.md",
        "docs/A.md",
        "contracts/.md",
        "",
    ] {
        let r = write_doc_op(
            &env.store, &env.tax, &env.paths, &f.meta.id, bad, "# X\n", None, None,
        );
        assert!(matches!(r, Err(OpError::Invalid(_))), "{bad}: {r:?}");
    }
    assert!(!env.paths.plans.join("shop/plan.md").exists());
}

#[test]
fn write_doc_writes_allowed_paths_with_frontmatter() {
    let env = Env::new();
    let f = env.create("Reviews");
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    for ok in [
        "research.md",
        "data-model.md",
        "quickstart.md",
        "contracts/api-v1.md",
    ] {
        write_doc_op(s, t, p, &f.meta.id, ok, "# Doc\n", None, None).unwrap();
    }
    let out = write_doc_op(
        s,
        t,
        p,
        &f.meta.id,
        "docs/api-notes.md",
        "# API notes\n\nText.\n",
        Some("TASK-009"),
        Some(Step::Implement),
    )
    .unwrap();
    let doc = out
        .docs
        .iter()
        .find(|d| d.path == "docs/api-notes.md")
        .unwrap();
    assert_eq!(doc.task.as_deref(), Some("TASK-009"));
    assert_eq!(doc.step, Some(Step::Implement));
    assert_eq!(doc.title, "API notes");
    assert_eq!(out.docs.len(), 5);
    let text = read(&out.dir.join("docs/api-notes.md"));
    assert!(text.ends_with("# API notes\n\nText.\n"), "{text}");
    // A doc without metadata is written as given.
    assert_eq!(read(&out.dir.join("research.md")), "# Doc\n");
}

#[test]
fn write_doc_analysis_records_hash() {
    let env = Env::new();
    let f = env.create("Product reviews");
    std::fs::write(f.dir.join("plan.md"), PLAN).unwrap();
    let plan = parse_plan(PLAN.as_bytes(), &f.dir.join("plan.md"));
    let want = tasks_hash(&plan);
    let md = "---\ntasks_hash: stale\n---\n# Analysis\n\nNo issues.\n";
    let out = write_doc_op(
        &env.store,
        &env.tax,
        &env.paths,
        &f.meta.id,
        "analysis.md",
        md,
        None,
        Some(Step::Analyze),
    )
    .unwrap();
    let doc = out.docs.iter().find(|d| d.path == "analysis.md").unwrap();
    assert_eq!(doc.tasks_hash.as_deref(), Some(want.as_str()));
    assert_eq!(doc.step, Some(Step::Analyze));
}

#[test]
fn checklist_tick_then_append_both_survive() {
    let env = Env::new();
    let f = env.create("Reviews");
    let id = &f.meta.id;
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    let md = "# Security Checklist: Reviews\n## Auth\n- [ ] CHK001 Who can edit? [Clarity]\n- [ ] CHK002 Rate limits?\n";
    write_checklist_op(s, t, p, id, "security", md).unwrap();
    // Web tick …
    set_checklist_item_op(s, t, p, id, "security", "CHK002", true).unwrap();
    // … then Claude appends.
    let more = "# Security Checklist\n## Data\n- [ ] CHK001 PII retention?\n";
    let out = write_checklist_op(s, t, p, id, "security", more).unwrap();
    let c = out
        .checklists
        .iter()
        .find(|c| c.domain == "security")
        .unwrap();
    assert_eq!(c.title, "Security Checklist: Reviews");
    let got: Vec<(&str, bool)> = c.items.iter().map(|i| (i.id.as_str(), i.checked)).collect();
    assert_eq!(
        got,
        vec![("CHK001", false), ("CHK002", true), ("CHK003", false)]
    );
    assert_eq!(c.items[2].text, "PII retention?");

    let r = set_checklist_item_op(s, t, p, id, "security", "CHK404", true);
    assert!(matches!(r, Err(OpError::NotFound(_))), "{r:?}");
    let r = set_checklist_item_op(s, t, p, id, "nope", "CHK001", true);
    assert!(matches!(r, Err(OpError::NotFound(_))), "{r:?}");
    let r = write_checklist_op(s, t, p, id, "../x", md);
    assert!(matches!(r, Err(OpError::Invalid(_))), "{r:?}");
}

#[test]
fn record_converge_status_transitions() {
    let env = Env::new();
    let f = env.create("Reviews");
    let id = &f.meta.id;
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    confirm(&f, &["FR-001"], true);
    let r1 = record_converge_op(s, t, p, id, 4, "2026-12-03").unwrap();
    assert_eq!(r1.meta.status, FeatureStatus::Active);
    let r2 = record_converge_op(s, t, p, id, 0, "2026-12-04").unwrap();
    assert_eq!(r2.meta.status, FeatureStatus::Converged);
    let r3 = record_converge_op(s, t, p, id, 2, "2026-12-05").unwrap();
    assert_eq!(r3.meta.status, FeatureStatus::Active);
    let rounds: Vec<(u32, u32, &str)> = r3
        .meta
        .converge
        .iter()
        .map(|c| (c.round, c.gaps, c.at.as_str()))
        .collect();
    assert_eq!(
        rounds,
        vec![
            (1, 4, "2026-12-03"),
            (2, 0, "2026-12-04"),
            (3, 2, "2026-12-05")
        ]
    );
}

#[test]
fn unknown_feature_is_not_found() {
    let env = Env::new();
    let r = record_converge_op(&env.store, &env.tax, &env.paths, "FEAT-shop-404", 0, TODAY);
    assert!(matches!(r, Err(OpError::NotFound(_))), "{r:?}");
    let r = record_converge_op(&env.store, &env.tax, &env.paths, "../x", 0, TODAY);
    assert!(matches!(r, Err(OpError::NotFound(_))), "{r:?}");
}

#[test]
fn constitution_roundtrip() {
    let env = Env::new();
    let f = env.create("Reviews");
    assert!(!f.has_constitution);
    assert_eq!(get_constitution_op(&env.paths, "Shop").unwrap(), None);
    update_constitution_op(
        &env.store,
        &env.tax,
        &env.paths,
        "Shop",
        "# Shop Constitution\n",
    )
    .unwrap();
    assert_eq!(
        get_constitution_op(&env.paths, "shop").unwrap().as_deref(),
        Some("# Shop Constitution\n")
    );
    assert!(env.paths.plans.join("shop/constitution.md").is_file());
    let f = env.store.get_feature(&f.meta.id).unwrap().unwrap();
    assert!(f.has_constitution);
    // Not indexed as a plan.
    assert!(env.store.plan_ids_for_project("shop").unwrap().is_empty());
}

#[test]
fn spec_writes_refuse_invalid_frontmatter() {
    let env = Env::new();
    let f = env.create("Reviews");
    let id = &f.meta.id;
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    let path = f.dir.join("spec.md");
    let broken = [
        "---\nid: FEAT-shop-001\ntrack: [unclosed\n---\n# Reviews\n",
        "---\nid: FEAT-shop-001\nstatus: active\ntrack:\n  proposed: [clarify]\n  confirmed: yes-please\n---\n# Reviews\n",
    ];
    for text in broken {
        std::fs::write(&path, text).unwrap();
        let r = update_spec_op(s, t, p, id, SPEC, None);
        assert!(
            matches!(&r, Err(OpError::Invalid(m)) if m.contains("spec.md frontmatter is invalid")),
            "{r:?}"
        );
        let r = set_track_op(s, t, p, id, vec![], BTreeMap::new(), true, TODAY);
        assert!(matches!(r, Err(OpError::Invalid(_))), "{r:?}");
        let r = record_converge_op(s, t, p, id, 0, TODAY);
        assert!(matches!(r, Err(OpError::Invalid(_))), "{r:?}");
        assert_eq!(read(&path), text);
    }
    // No frontmatter at all is still adopted.
    std::fs::write(&path, "# Reviews\n\nBody.\n").unwrap();
    let out = record_converge_op(s, t, p, id, 1, TODAY).unwrap();
    assert_eq!(out.meta.converge.len(), 1);
}

#[test]
fn write_checklist_requires_items() {
    let env = Env::new();
    let f = env.create("Reviews");
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    let r = write_checklist_op(s, t, p, &f.meta.id, "security", "# Security\n\nNothing.\n");
    assert!(matches!(r, Err(OpError::Invalid(_))), "{r:?}");
    assert!(!f.dir.join("checklists/security.md").exists());
    let fenced = "# Security\n~~~\n- [ ] CHK001 in a fence\n~~~\n";
    let r = write_checklist_op(s, t, p, &f.meta.id, "security", fenced);
    assert!(matches!(r, Err(OpError::Invalid(_))), "{r:?}");
}

#[test]
fn write_doc_rejects_evidence_paths() {
    let env = Env::new();
    let f = env.create("Reviews");
    for bad in ["evidence/x.md", "evidence/PLAN-shop-001.jsonl"] {
        let r = write_doc_op(
            &env.store, &env.tax, &env.paths, &f.meta.id, bad, "# X\n", None, None,
        );
        assert!(matches!(r, Err(OpError::Invalid(_))), "{bad}: {r:?}");
    }
    assert!(!f.dir.join("evidence").exists());
}

// --- converge gate (spec §6) ---

const SPEC2: &str = "# Feature Specification: Product reviews

## Requirements
- **FR-001**: Shoppers can post a review.
- **SC-001**: 90% finish in under 2 minutes.
";

fn create2(env: &Env) -> Feature {
    create_feature_op(
        &env.store,
        &env.tax,
        &env.paths,
        "shop",
        "Reviews",
        None,
        SPEC2,
        None,
        plan_atlas::feature::FeatureKind::Feature,
        TODAY,
    )
    .unwrap()
}

#[test]
fn zero_gaps_with_unverified_requirements_stays_active() {
    let env = Env::new();
    let f = create2(&env);
    let out = record_converge_op(&env.store, &env.tax, &env.paths, &f.meta.id, 0, TODAY).unwrap();
    let round = out.meta.converge.last().unwrap();
    assert_eq!((round.gaps, round.unverified), (0, 2));
    assert_eq!(out.meta.status, FeatureStatus::Active);
}

#[test]
fn zero_gaps_and_all_verified_converges() {
    let env = Env::new();
    let f = create2(&env);
    confirm(&f, &["FR-001", "SC-001"], true);
    let out = record_converge_op(&env.store, &env.tax, &env.paths, &f.meta.id, 0, TODAY).unwrap();
    assert_eq!(out.meta.converge.last().unwrap().unverified, 0);
    assert_eq!(out.meta.status, FeatureStatus::Converged);
}

#[test]
fn gaps_with_all_verified_stays_active() {
    let env = Env::new();
    let f = create2(&env);
    confirm(&f, &["FR-001", "SC-001"], true);
    let out = record_converge_op(&env.store, &env.tax, &env.paths, &f.meta.id, 1, TODAY).unwrap();
    let round = out.meta.converge.last().unwrap();
    assert_eq!((round.gaps, round.unverified), (1, 0));
    assert_eq!(out.meta.status, FeatureStatus::Active);
}

#[test]
fn confirming_the_last_requirement_does_not_change_status() {
    let env = Env::new();
    let f = create2(&env);
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    confirm(&f, &["FR-001"], true);
    let out = record_converge_op(s, t, p, &f.meta.id, 0, TODAY).unwrap();
    assert_eq!(out.meta.converge.last().unwrap().unverified, 1);
    assert_eq!(out.meta.status, FeatureStatus::Active);

    confirm(&f, &["SC-001"], true);
    plan_atlas::index::index_feature_dir(s, t, &f.dir).unwrap();
    let now = s.get_feature(&f.meta.id).unwrap().unwrap();
    assert_eq!(now.derived.coverage.unverified(), 0);
    assert_eq!(now.meta.status, FeatureStatus::Active);

    let out = record_converge_op(s, t, p, &f.meta.id, 0, TODAY).unwrap();
    assert_eq!(out.meta.status, FeatureStatus::Converged);
}

// --- fix plans (spec-lineage §5.2) ---

#[test]
fn confirming_a_requirement_with_an_open_fix_is_refused() {
    let env = Env::new();
    let f = env.create("Reviews");
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    let fix = p.plans.join("shop/fix.md");
    std::fs::write(
        &fix,
        format!(
            "---\nid: PLAN-shop-021\nproject: shop\ntitle: Fix\nfixes: [{}/FR-001]\n---\n## 04. Task Breakdown\n\n### TASK-001: Fix\n- status: todo\n",
            f.meta.id
        ),
    )
    .unwrap();
    plan_atlas::index::index_file(s, t, &p.plans, &fix).unwrap();
    let confirmations = plan_atlas::evidence::confirmations_path(&f.dir);
    match plan_atlas::feature::ops::confirm_requirement_op(s, t, p, &f.meta.id, "FR-001", true) {
        Err(OpError::Invalid(m)) => assert!(m.contains("PLAN-shop-021"), "{m}"),
        other => panic!("expected Invalid, got {other:?}"),
    }
    assert!(!confirmations.exists());
    // Revoking stays allowed.
    plan_atlas::feature::ops::confirm_requirement_op(s, t, p, &f.meta.id, "FR-001", false).unwrap();
}

// --- spec change log (spec-lineage §6) ---

const SPEC_V2: &str = "# Feature Specification: Product reviews

## Requirements
- **FR-001**: Shoppers can post a review of at most 1000 characters.
- **FR-002**: Shop owners can reply.
";

/// A feature with FR-001 and a plan.md (the spec is locked).
fn locked(env: &Env) -> Feature {
    let f = env.create("Product reviews");
    let path = f.dir.join("plan.md");
    std::fs::write(&path, PLAN).unwrap();
    plan_atlas::index::index_file(&env.store, &env.tax, &env.paths.plans, &path).unwrap();
    f
}

fn confirmed_ids(f: &Feature) -> Vec<String> {
    plan_atlas::evidence::read_confirmed(&plan_atlas::evidence::confirmations_path(&f.dir))
        .0
        .into_iter()
        .collect()
}

#[test]
fn spec_with_a_plan_requires_a_reason() {
    let env = Env::new();
    let f = locked(&env);
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    let before = read(&f.dir.join("spec.md"));
    for reason in [None, Some("  ")] {
        match update_spec_op(s, t, p, &f.meta.id, SPEC_V2, reason) {
            Err(OpError::Invalid(m)) => assert!(m.contains("reason"), "{m}"),
            other => panic!("expected Invalid, got {other:?}"),
        }
        assert_eq!(read(&f.dir.join("spec.md")), before);
    }
}

#[test]
fn lock_does_not_depend_on_track_confirmation() {
    let env = Env::new();
    let f = locked(&env);
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    set_track_op(
        s,
        t,
        p,
        &f.meta.id,
        vec![OptStep::Analyze],
        BTreeMap::new(),
        false,
        TODAY,
    )
    .unwrap();
    assert!(matches!(
        update_spec_op(s, t, p, &f.meta.id, SPEC_V2, None),
        Err(OpError::Invalid(_))
    ));
}

#[test]
fn change_is_logged_with_reason_and_ids() {
    let env = Env::new();
    let f = locked(&env);
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    let out = update_spec_op(s, t, p, &f.meta.id, SPEC_V2, Some("Limit cut to 1000")).unwrap();
    let c = &out.meta.changes;
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].reason, "Limit cut to 1000");
    assert_eq!(c[0].added, ["FR-002"]);
    assert!(c[0].removed.is_empty());
    assert_eq!(c[0].changed, ["FR-001"]);
    assert!(c[0].at.contains('T'), "{}", c[0].at);
    // Stored in the spec's frontmatter, not in the agent's body.
    assert!(read(&f.dir.join("spec.md")).contains("changes:"));
    let fresh = plan_atlas::feature::parse_spec(read(&f.dir.join("spec.md")).as_bytes(), &f.dir);
    assert_eq!(fresh.meta.changes, out.meta.changes);
}

/// `HH:MM:SS.mmm` then the offset: a change and a completion in the same
/// second still order correctly.
fn has_millis(at: &str) -> bool {
    let time = at.split('T').nth(1).unwrap_or_default();
    let b = time.as_bytes();
    b.len() > 12
        && b[8] == b'.'
        && b[9..12].iter().all(u8::is_ascii_digit)
        && !b[12].is_ascii_digit()
}

#[test]
fn change_time_has_milliseconds() {
    let env = Env::new();
    let f = locked(&env);
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    let out = update_spec_op(s, t, p, &f.meta.id, SPEC_V2, Some("Limit cut to 1000")).unwrap();
    let at = &out.meta.changes[0].at;
    assert!(has_millis(at), "{at}");
    assert!(plan_atlas::lineage::rfc3339_nanos(at).is_some(), "{at}");
}

#[test]
fn edit_touching_no_requirement_is_logged_empty() {
    let env = Env::new();
    let f = locked(&env);
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    let md = format!("{SPEC}\n## Notes\nA typo fixed.\n");
    let out = update_spec_op(s, t, p, &f.meta.id, &md, Some("typo")).unwrap();
    let c = &out.meta.changes;
    assert_eq!(c.len(), 1);
    assert!(c[0].added.is_empty() && c[0].removed.is_empty() && c[0].changed.is_empty());
}

#[test]
fn spec_without_a_plan_is_not_logged() {
    let env = Env::new();
    let f = env.create("Product reviews");
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    set_track_op(s, t, p, &f.meta.id, vec![], BTreeMap::new(), true, TODAY).unwrap();
    let out = update_spec_op(s, t, p, &f.meta.id, SPEC_V2, None).unwrap();
    assert!(out.meta.changes.is_empty());
    let out = update_spec_op(s, t, p, &f.meta.id, SPEC, Some("clarified")).unwrap();
    assert!(out.meta.changes.is_empty());
    assert!(!read(&f.dir.join("spec.md")).contains("changes:"));
}

#[test]
fn changing_a_requirement_revokes_its_confirmation() {
    let env = Env::new();
    let f = locked(&env);
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    confirm(&f, &["FR-001"], true);
    assert_eq!(confirmed_ids(&f), ["FR-001"]);
    let out = update_spec_op(s, t, p, &f.meta.id, SPEC_V2, Some("limit")).unwrap();
    assert!(confirmed_ids(&f).is_empty());
    let r = &out.derived.coverage.requirements[0];
    assert!(!r.confirmed);
    assert_eq!(
        r.changed_at.as_deref(),
        Some(out.meta.changes[0].at.as_str())
    );
}

#[test]
fn removing_a_requirement_revokes_its_confirmation() {
    let env = Env::new();
    let f = locked(&env);
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    confirm(&f, &["FR-001"], true);
    let md =
        "# Feature Specification: Product reviews\n\n## Requirements\n- **FR-002**: Replies.\n";
    let out = update_spec_op(s, t, p, &f.meta.id, md, Some("dropped")).unwrap();
    assert_eq!(out.meta.changes[0].removed, ["FR-001"]);
    assert!(confirmed_ids(&f).is_empty());
    assert!(
        out.derived
            .coverage
            .requirements
            .iter()
            .all(|r| r.id != "FR-001")
    );
}

#[test]
fn changes_survive_later_updates_and_set_track() {
    let env = Env::new();
    let f = locked(&env);
    let (s, t, p) = (&env.store, &env.tax, &env.paths);
    let id = &f.meta.id;
    let first = update_spec_op(s, t, p, id, SPEC_V2, Some("one"))
        .unwrap()
        .meta
        .changes;
    set_track_op(
        s,
        t,
        p,
        id,
        vec![OptStep::Analyze],
        BTreeMap::new(),
        true,
        TODAY,
    )
    .unwrap();
    record_converge_op(s, t, p, id, 1, TODAY).unwrap();
    // The agent sends stale frontmatter with its own `changes`.
    let md = format!("---\nchanges: []\ntitle: X\n---\n{SPEC_V2}\n## Notes\nMore.\n");
    let out = update_spec_op(s, t, p, id, &md, Some("two")).unwrap();
    assert_eq!(out.meta.changes.len(), 2);
    assert_eq!(out.meta.changes[0], first[0]);
    assert_eq!(out.meta.changes[1].reason, "two");
}

// --- small specs (spec-lineage §4) ---

use plan_atlas::feature::FeatureKind;

const SMALL: &str = "# Spec: Bump axum to 0.8

## Problem
axum 0.7 is out of support.

## Requirements
- **FR-001**: The project builds and runs with axum 0.8.
- **FR-002**: Every existing route answers as before.

## Out of scope
- No API behaviour change.
";

fn small(env: &Env, title: &str, md: &str) -> Result<Feature, OpError> {
    create_feature_op(
        &env.store,
        &env.tax,
        &env.paths,
        "shop",
        title,
        None,
        md,
        Some("- [ ] CHK001 ignored for small specs\n"),
        FeatureKind::Small,
        TODAY,
    )
}

fn codes(f: &Feature) -> Vec<String> {
    f.spec.warnings.iter().map(|w| w.code.clone()).collect()
}

#[test]
fn small_spec_is_created_with_a_one_task_plan() {
    let env = Env::new();
    let f = small(&env, "Bump axum to 0.8", SMALL).unwrap();
    assert_eq!(f.meta.kind, FeatureKind::Small);
    let plan_id = f.plan_id.clone().expect("plan created");
    let plan = env.store.get_plan(&plan_id).unwrap().unwrap();
    assert_eq!(plan.title, "Bump axum to 0.8");
    assert_eq!(plan.feature.as_deref(), Some(f.meta.feature.as_str()));
    assert_eq!(plan.tasks.len(), 1);
    let t = &plan.tasks[0];
    assert_eq!(t.id, "TASK-001");
    assert_eq!(t.name, "Bump axum to 0.8");
    assert_eq!(t.status, plan_atlas::plan::TaskStatus::Todo);
    assert_eq!(t.complexity, Some(2));
    assert_eq!(t.covers, ["FR-001", "FR-002"]);
    assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
    assert!(f.dir.join("plan.md").is_file());
    // requirements_checklist is ignored for small specs.
    assert!(f.checklists.is_empty());
}

#[test]
fn small_spec_is_active_and_confirmed() {
    let env = Env::new();
    let f = small(&env, "Bump axum to 0.8", SMALL).unwrap();
    assert_eq!(f.meta.status, FeatureStatus::Active);
    assert!(f.meta.track.confirmed);
    assert!(f.meta.track.proposed.is_empty());
    assert_eq!(f.meta.track.confirmed_at.as_deref(), Some(TODAY));
    for step in ["clarify", "checklist", "analyze"] {
        assert_eq!(f.meta.track.reasons[step], "small spec", "{step}");
    }
    let text = read(&f.dir.join("spec.md"));
    assert!(text.contains("kind: small"), "{text}");
}

#[test]
fn small_spec_without_requirements_is_refused() {
    let env = Env::new();
    let md = "# Spec: Tidy\n\n## Problem\nMess.\n\n## Requirements\n- **SC-001**: Nothing.\n";
    match small(&env, "Tidy", md) {
        Err(OpError::Invalid(m)) => assert!(m.contains("FR-"), "{m}"),
        other => panic!("expected Invalid, got {other:?}"),
    }
    let shop = env.paths.plans.join("shop");
    let dirs: Vec<_> = std::fs::read_dir(&shop)
        .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).collect())
        .unwrap_or_default();
    assert!(dirs.is_empty(), "{dirs:?}");
}

#[test]
fn small_spec_shares_the_feature_number_sequence() {
    let env = Env::new();
    let a = env.create("Reviews");
    let b = small(&env, "Bump axum to 0.8", SMALL).unwrap();
    assert_eq!(a.meta.id, "FEAT-shop-001");
    assert_eq!(b.meta.id, "FEAT-shop-002");
    assert!(b.meta.feature.starts_with("002-"), "{}", b.meta.feature);
}

#[test]
fn small_spec_without_out_of_scope_warns() {
    let env = Env::new();
    let md = SMALL.split("## Out of scope").next().unwrap();
    let f = small(&env, "Bump axum", md).unwrap();
    assert!(codes(&f).contains(&"small_spec_no_scope".to_string()));
    let g = small(&env, "Bump tokio", SMALL).unwrap();
    assert!(!codes(&g).contains(&"small_spec_no_scope".to_string()));
}

#[test]
fn small_spec_that_grew_warns() {
    let env = Env::new();
    let four = SMALL.replace(
        "- **FR-002**: Every existing route answers as before.\n",
        "- **FR-002**: a.\n- **FR-003**: b.\n- **FR-004**: c.\n",
    );
    let f = small(&env, "Four", &four).unwrap();
    assert!(codes(&f).contains(&"small_spec_grew".to_string()));

    let g = small(&env, "Six tasks", SMALL).unwrap();
    assert!(!codes(&g).contains(&"small_spec_grew".to_string()));
    let path = g.dir.join("plan.md");
    let mut more = String::new();
    for n in 2..=6 {
        more.push_str(&format!(
            "### TASK-00{n}: More\n- complexity: 1\n- status: todo\n\n"
        ));
    }
    // Tasks are read only under section 04.
    let md = read(&path).replace("## 05.", &format!("{more}## 05."));
    std::fs::write(&path, md).unwrap();
    plan_atlas::index::index_file(&env.store, &env.tax, &env.paths.plans, &path).unwrap();
    let g = env.store.get_feature(&g.meta.id).unwrap().unwrap();
    assert!(codes(&g).contains(&"small_spec_grew".to_string()));
}

#[test]
fn spec_without_kind_is_a_feature() {
    let env = Env::new();
    let f = env.create("Reviews");
    assert_eq!(f.meta.kind, FeatureKind::Feature);
    assert!(!read(&f.dir.join("spec.md")).contains("kind:"));
    let summary = env.store.list_features(Some("shop")).unwrap();
    assert_eq!(summary[0].kind, FeatureKind::Feature);
    // A spec written before 0.4 has no `kind` key.
    let old = "---\nid: FEAT-shop-009\nproject: shop\ntitle: Old\nstatus: active\n---\n# Old\n";
    let spec = plan_atlas::feature::parse_spec(old.as_bytes(), Path::new("/x/shop/009-old"));
    assert_eq!(spec.meta.kind, FeatureKind::Feature);
    assert!(spec.warnings.is_empty(), "{:?}", spec.warnings);
}
