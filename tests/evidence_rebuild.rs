//! Evidence lives in files next to the plan, so it survives deleting the
//! SQLite index (spec §4.1, §11).

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use plan_atlas::config::Paths;
use plan_atlas::evidence::Via;
use plan_atlas::evidence::ops::{EvidenceInput, complete_task_op};
use plan_atlas::feature::coverage::ReqState;
use plan_atlas::feature::ops::create_feature_op;
use plan_atlas::index::{Indexer, index_file};
use plan_atlas::ops::set_task_status_op;
use plan_atlas::plan::TaskStatus;
use plan_atlas::store::Store;
use plan_atlas::taxonomy::Taxonomy;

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
";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

#[test]
fn evidence_survives_deleting_the_database() {
    let home = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(home.path().to_path_buf());
    paths.ensure().unwrap();
    let tax = Taxonomy::embedded_default();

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

    let feature_id = {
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
        let plan_path = f.dir.join("plan.md");
        std::fs::write(&plan_path, PLAN).unwrap();
        index_file(&store, &tax, &paths.plans, &plan_path).unwrap();
        set_task_status_op(
            &store,
            &tax,
            &paths,
            "PLAN-shop-001",
            "TASK-001",
            TaskStatus::InProgress,
            Via::Mcp,
        )
        .unwrap();
        let out = complete_task_op(
            &store,
            &tax,
            &paths,
            "PLAN-shop-001",
            "TASK-001",
            Some(EvidenceInput {
                commits: vec![sha],
                ..Default::default()
            }),
            Via::Mcp,
            Some(r),
        )
        .unwrap();
        assert_eq!(out.level, plan_atlas::evidence::TaskLevel::Implemented);
        f.meta.id
    }; // the store is dropped here, closing the database

    for suffix in ["", "-wal", "-shm"] {
        let p = format!("{}{suffix}", paths.db.display());
        if Path::new(&p).exists() {
            std::fs::remove_file(&p).unwrap();
        }
    }
    assert!(!paths.db.exists());

    let tax = Arc::new(tax);
    let store = Arc::new(Store::open(&paths.db, tax.clone()).unwrap());
    Indexer::new(paths.clone(), store.clone(), tax)
        .full_scan()
        .unwrap();
    let feature = store.get_feature(&feature_id).unwrap().expect("feature");
    let fr = &feature.derived.coverage.requirements[0];
    assert_eq!(fr.id, "FR-001");
    assert_eq!(fr.state, ReqState::Implemented);
    assert_eq!(feature.evidence.len(), 1);
    assert!(feature.evidence[0].completion.commits[0].verified);
}
