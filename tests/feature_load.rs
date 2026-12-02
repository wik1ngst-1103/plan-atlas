use std::path::{Path, PathBuf};

use plan_atlas::feature::{FeatureStatus, Step, load_feature};
use plan_atlas::taxonomy::Taxonomy;

const SPEC: &str = "---
id: FEAT-shop-003
project: shop
feature: 003-product-reviews
title: Đánh giá sản phẩm
status: active
created: 2026-12-01
track:
  proposed: [checklist]
  confirmed: true
  confirmed_at: 2026-12-02
---
# Feature Specification: Đánh giá sản phẩm

## Requirements
- **FR-001**: Shoppers can post a review to the moderation queue.
";

const PLAN: &str = "---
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

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// `<root>/shop/003-product-reviews` with spec, plan, one checklist and docs.
fn fixture(root: &Path) -> PathBuf {
    let dir = root.join("shop").join("003-product-reviews");
    write(&dir.join("spec.md"), SPEC);
    write(&dir.join("plan.md"), PLAN);
    write(
        &dir.join("checklists/security.md"),
        "# Security\n- [x] CHK001 Inputs validated\n- [ ] CHK002 Rate limited\n",
    );
    write(
        &dir.join("docs/notes.md"),
        "# Notes\nSpam heuristics xyzzy\n",
    );
    write(&dir.join("research.md"), "# Research\nPrior art\n");
    write(&dir.join(".hidden/secret.md"), "# Hidden\n");
    write(&dir.join("docs/image.png"), "not markdown");
    write(&root.join("shop/constitution.md"), "# Constitution\n");
    dir
}

#[test]
fn load_feature_fixture() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = fixture(tmp.path());
    let tax = Taxonomy::embedded_default();
    let (f, plan) = load_feature(&tax, &dir).unwrap();

    assert_eq!(f.meta.id, "FEAT-shop-003");
    assert_eq!(f.meta.status, FeatureStatus::Active);
    assert_eq!(f.spec.meta, f.meta);
    assert_eq!(f.plan_id.as_deref(), Some("PLAN-shop-003"));
    let plan = plan.expect("plan.md parsed");
    assert_eq!(plan.tasks.len(), 2);
    assert_eq!(plan.feature.as_deref(), Some("003-product-reviews"));

    let domains: Vec<_> = f.checklists.iter().map(|c| c.domain.as_str()).collect();
    assert_eq!(domains, vec!["security"]);
    assert_eq!(f.checklists[0].items.len(), 2);
    let docs: Vec<_> = f.docs.iter().map(|d| d.path.as_str()).collect();
    assert_eq!(docs, vec!["docs/notes.md", "research.md"]);

    assert_eq!(f.derived.current, Some(Step::Implement));
    assert!(!f.derived.gate_open);
    assert!(f.has_constitution);
    assert_eq!(f.dir, dir);
}

#[test]
fn load_feature_without_plan_or_constitution() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("shop").join("004-wishlist");
    write(
        &dir.join("spec.md"),
        "---\ntitle: Wishlist\n---\n# Wishlist\n",
    );
    let (f, plan) = load_feature(&Taxonomy::embedded_default(), &dir).unwrap();
    assert!(plan.is_none());
    assert_eq!(f.plan_id, None);
    assert!(f.checklists.is_empty() && f.docs.is_empty());
    assert!(!f.has_constitution);
    assert_eq!(f.derived.current, Some(Step::Specify));
}

#[cfg(unix)]
#[test]
fn load_feature_skips_symlink_loops() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = fixture(tmp.path());
    std::os::unix::fs::symlink("..", dir.join("docs/up")).unwrap();
    std::os::unix::fs::symlink(&dir, dir.join("self")).unwrap();
    let (f, _) = load_feature(&Taxonomy::embedded_default(), &dir).unwrap();
    let docs: Vec<_> = f.docs.iter().map(|d| d.path.as_str()).collect();
    assert_eq!(docs, vec!["docs/notes.md", "research.md"]);
}
