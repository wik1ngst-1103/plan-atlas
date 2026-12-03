use std::sync::Arc;
use std::time::Duration;

use plan_atlas::config::Paths;
use plan_atlas::events::LiveEvent;
use plan_atlas::index::Indexer;
use plan_atlas::plan::write_atomic;
use plan_atlas::store::{PlanFilter, Store};
use plan_atlas::taxonomy::Taxonomy;
use tempfile::TempDir;
use tokio::sync::broadcast;

fn plan_md(id: &str) -> String {
    format!(
        "---\nid: {id}\nproject: demo\ntitle: Plan {id}\ntags: [backend]\ncreated: 2026-11-27\n---\n\n# Plan {id}\n\nbody\n"
    )
}

fn setup() -> (TempDir, Paths, Arc<Store>, Indexer) {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(dir.path().to_path_buf());
    paths.ensure().unwrap();
    let tax = Arc::new(Taxonomy::embedded_default());
    let store = Arc::new(Store::open(&paths.db, tax.clone()).unwrap());
    let idx = Indexer::new(paths.clone(), store.clone(), tax);
    (dir, paths, store, idx)
}

fn count(store: &Store) -> usize {
    store.list_plans(&PlanFilter::default()).unwrap().len()
}

#[test]
fn full_scan_indexes_and_prunes() {
    let (_d, paths, store, idx) = setup();
    let a = paths.plans.join("a.md");
    let b = paths.plans.join("sub").join("b.md");
    std::fs::create_dir_all(b.parent().unwrap()).unwrap();
    std::fs::write(&a, plan_md("demo-1")).unwrap();
    std::fs::write(&b, plan_md("demo-2")).unwrap();
    std::fs::write(paths.plans.join(".hidden.md"), plan_md("demo-3")).unwrap();
    std::fs::write(paths.plans.join("note.txt"), "x").unwrap();

    let r = idx.full_scan().unwrap();
    assert_eq!((r.indexed, r.removed), (2, 0));
    assert_eq!(count(&store), 2);

    std::fs::remove_file(&b).unwrap();
    let r = idx.full_scan().unwrap();
    assert_eq!(r.removed, 1);
    assert_eq!(count(&store), 1);
}

async fn next_event(rx: &mut broadcast::Receiver<LiveEvent>, want: &str) {
    let found = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Ok(LiveEvent::PlanChanged { plan_id }) = rx.recv().await
                && plan_id == want
            {
                return;
            }
        }
    })
    .await;
    assert!(found.is_ok(), "no PlanChanged for {want}");
}

#[tokio::test]
async fn watch_picks_up_new_file() {
    let (_d, paths, store, idx) = setup();
    let (tx, mut rx) = broadcast::channel(16);
    let _h = idx.watch(tx).unwrap();

    let f = paths.plans.join("new.md");
    write_atomic(&f, plan_md("demo-9").as_bytes()).unwrap();
    next_event(&mut rx, "demo-9").await;
    assert_eq!(count(&store), 1);

    std::fs::remove_file(&f).unwrap();
    next_event(&mut rx, "demo-9").await;
    assert_eq!(count(&store), 0);
}

const SPEC: &str = "---
id: FEAT-shop-003
project: shop
feature: 003-product-reviews
title: Product reviews
status: active
created: 2026-12-01
track:
  proposed: [checklist]
  confirmed: true
  confirmed_at: 2026-12-02
---
# Feature Specification: Product reviews

## Requirements
- **FR-001**: Shoppers can post a review.
";

const FEATURE_PLAN: &str = "---
id: PLAN-shop-003
project: shop
title: Product reviews plan
feature: 003-product-reviews
created: 2026-12-02
---
## 04. Task Breakdown

### TASK-001: Review model
- complexity: 2
- status: done

Body.

### TASK-002: Review API
- complexity: 3
- depends_on: [TASK-001]
- status: in_progress

Body.
";

fn write(path: &std::path::Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// `<plans>/shop/003-product-reviews` with spec and plan, plus a flat plan.
fn feature_fixture(paths: &Paths) -> std::path::PathBuf {
    let dir = paths.plans.join("shop").join("003-product-reviews");
    write(&dir.join("spec.md"), SPEC);
    write(&dir.join("plan.md"), FEATURE_PLAN);
    write(&dir.join("research.md"), "# Research\nPrior art\n");
    write(
        &paths.plans.join("shop").join("flat.md"),
        &plan_md("demo-1"),
    );
    dir
}

#[test]
fn scan_indexes_feature_and_its_plan() {
    let (_d, paths, store, idx) = setup();
    let dir = feature_fixture(&paths);

    let r = idx.full_scan().unwrap();
    assert_eq!((r.indexed, r.features, r.removed), (2, 1, 0));
    assert_eq!(count(&store), 2);
    let features = store.list_features(None).unwrap();
    assert_eq!(features.len(), 1);
    assert_eq!(features[0].id, "FEAT-shop-003");
    assert_eq!(store.feature_dir("FEAT-shop-003").unwrap(), Some(dir));
    let plan = store.get_plan("PLAN-shop-003").unwrap().unwrap();
    assert_eq!(plan.feature.as_deref(), Some("003-product-reviews"));
    // the feature's research.md is a doc, not a plan
    let f = store.get_feature("FEAT-shop-003").unwrap().unwrap();
    assert_eq!(f.docs.len(), 1);

    // a rescan is stable
    let r = idx.full_scan().unwrap();
    assert_eq!((r.indexed, r.features, r.removed), (2, 1, 0));
}

#[test]
fn scan_removes_deleted_feature() {
    let (_d, paths, store, idx) = setup();
    let dir = feature_fixture(&paths);
    idx.full_scan().unwrap();
    assert_eq!(store.list_features(None).unwrap().len(), 1);

    std::fs::remove_dir_all(&dir).unwrap();
    let r = idx.full_scan().unwrap();
    assert_eq!(r.features, 0);
    assert!(r.removed >= 2, "plan and feature removed: {r:?}");
    assert!(store.list_features(None).unwrap().is_empty());
    assert!(store.get_feature("FEAT-shop-003").unwrap().is_none());
    assert!(store.get_plan("PLAN-shop-003").unwrap().is_none());
    assert_eq!(count(&store), 1);
}

#[tokio::test]
async fn watch_reindexes_feature_on_checklist_change() {
    let (_d, paths, store, idx) = setup();
    let dir = feature_fixture(&paths);
    idx.full_scan().unwrap();
    let (tx, mut rx) = broadcast::channel(64);
    let idx = Indexer::new(
        paths.clone(),
        store.clone(),
        Arc::new(Taxonomy::embedded_default()),
    );
    std::fs::create_dir_all(dir.join("checklists")).unwrap();
    let _h = idx.watch(tx).unwrap();

    write_atomic(
        &dir.join("checklists").join("security.md"),
        b"# Security\n- [ ] CHK001 Inputs validated\n",
    )
    .unwrap();
    let found = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            if let Ok(LiveEvent::FeatureChanged { feature_id }) = rx.recv().await
                && feature_id == "FEAT-shop-003"
            {
                return;
            }
        }
    })
    .await;
    assert!(found.is_ok(), "no FeatureChanged within 3 s");
    let f = store.get_feature("FEAT-shop-003").unwrap().unwrap();
    assert_eq!(f.checklists.len(), 1);
    assert_eq!(f.checklists[0].items[0].id, "CHK001");
    assert_eq!(f.checklists[0].items[0].text, "Inputs validated");
}

#[test]
fn task_status_change_reindexes_feature() {
    let (_d, paths, store, idx) = setup();
    let dir = feature_fixture(&paths);
    idx.full_scan().unwrap();
    let tax = Taxonomy::embedded_default();
    let before = store.get_feature("FEAT-shop-003").unwrap().unwrap().derived;

    plan_atlas::ops::set_task_status_op(
        &store,
        &tax,
        &paths,
        "PLAN-shop-003",
        "TASK-002",
        plan_atlas::plan::TaskStatus::Done,
        plan_atlas::evidence::Via::Web,
    )
    .unwrap();

    let after = store.get_feature("FEAT-shop-003").unwrap().unwrap().derived;
    let (expected, _) = plan_atlas::feature::load_feature(&tax, &dir).unwrap();
    assert_ne!(before, after);
    assert_eq!(after, expected.derived);
}

#[test]
fn search_finds_doc_intro_text() {
    let (_d, paths, store, idx) = setup();
    let dir = feature_fixture(&paths);
    write(
        &dir.join("docs/notes.md"),
        "# Notes\n\nThe zanzibarian approach wins.\n",
    );
    idx.full_scan().unwrap();
    let r = store.search("zanzibarian", 10).unwrap();
    assert_eq!(r.features.len(), 1);
    assert_eq!(r.features[0].id, "FEAT-shop-003");
}

// --- lineage: fix plans ---

fn fix_plan_md(id: &str, fixes: &str) -> String {
    format!(
        "---\nid: {id}\nproject: shop\ntitle: Fix {id}\nfixes: [{fixes}]\ncreated: 2026-12-04\n---\n## 04. Task Breakdown\n\n### TASK-001: Fix it\n- complexity: 1\n- status: todo\n"
    )
}

/// Rename the spec's title on disk without reindexing, so a later reindex
/// of the feature is visible in the store.
fn retitle_spec(dir: &std::path::Path, title: &str) {
    let spec = std::fs::read_to_string(dir.join("spec.md")).unwrap();
    write(
        &dir.join("spec.md"),
        &spec.replace("title: Product reviews", &format!("title: {title}")),
    );
}

#[test]
fn indexing_a_fix_plan_reindexes_its_feature() {
    let (_d, paths, store, idx) = setup();
    let dir = feature_fixture(&paths);
    idx.full_scan().unwrap();
    retitle_spec(&dir, "Reviews v2");
    let fix = paths.plans.join("shop").join("fix.md");
    write(&fix, &fix_plan_md("PLAN-shop-021", "FEAT-shop-003/FR-001"));

    let tax = Taxonomy::embedded_default();
    let id = plan_atlas::index::index_file(&store, &tax, &paths.plans, &fix).unwrap();
    assert_eq!(id.as_deref(), Some("PLAN-shop-021"));
    let plan = store.get_plan("PLAN-shop-021").unwrap().unwrap();
    assert_eq!(plan.fixes, vec!["FEAT-shop-003/FR-001"]);
    assert!(
        plan.warnings.iter().all(|w| w.code != "invalid_fixes"),
        "{:?}",
        plan.warnings
    );
    let f = store.get_feature("FEAT-shop-003").unwrap().unwrap();
    assert_eq!(f.meta.title, "Reviews v2");
    assert_eq!(store.fix_plans_for("FEAT-shop-003").unwrap().len(), 1);
}

#[tokio::test]
async fn deleting_a_fix_plan_reindexes_its_feature() {
    let (_d, paths, store, idx) = setup();
    let dir = feature_fixture(&paths);
    let fix = paths.plans.join("shop").join("fix.md");
    write(&fix, &fix_plan_md("PLAN-shop-021", "FEAT-shop-003/FR-001"));
    idx.full_scan().unwrap();
    assert_eq!(store.fix_plans_for("FEAT-shop-003").unwrap().len(), 1);
    retitle_spec(&dir, "Reviews v2");

    let (tx, mut rx) = broadcast::channel(64);
    let idx = Indexer::new(
        paths.clone(),
        store.clone(),
        Arc::new(Taxonomy::embedded_default()),
    );
    let _h = idx.watch(tx).unwrap();
    std::fs::remove_file(&fix).unwrap();
    next_event(&mut rx, "PLAN-shop-021").await;
    assert!(store.fix_plans_for("FEAT-shop-003").unwrap().is_empty());
    let f = store.get_feature("FEAT-shop-003").unwrap().unwrap();
    assert_eq!(f.meta.title, "Reviews v2");
}

#[test]
fn fix_plan_for_a_missing_feature_gets_a_warning() {
    let (_d, paths, store, idx) = setup();
    feature_fixture(&paths);
    let shop = paths.plans.join("shop");
    write(
        &shop.join("a.md"),
        &fix_plan_md("PLAN-shop-021", "FEAT-shop-009/FR-001"),
    );
    write(
        &shop.join("b.md"),
        &fix_plan_md("PLAN-shop-022", "FEAT-shop-003/FR-404"),
    );
    write(
        &shop.join("c.md"),
        &fix_plan_md(
            "PLAN-shop-023",
            "FEAT-shop-003/FR-001, FEAT-shop-004/FR-001",
        ),
    );
    write(
        &shop.join("d.md"),
        &fix_plan_md("PLAN-shop-024", "not a ref"),
    );
    idx.full_scan().unwrap();
    for id in [
        "PLAN-shop-021",
        "PLAN-shop-022",
        "PLAN-shop-023",
        "PLAN-shop-024",
    ] {
        let plan = store.get_plan(id).unwrap().expect("plan still indexed");
        assert!(
            plan.warnings.iter().any(|w| w.code == "invalid_fixes"),
            "{id}: {:?}",
            plan.warnings
        );
    }
    assert!(store.fix_plans_for("FEAT-shop-009").unwrap().len() == 1);
}
