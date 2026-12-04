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

// --- evidence and coverage (spec §5.3, §4.2) ---

fn evidence_fixture(root: &Path) -> PathBuf {
    let dir = fixture(root);
    let plan = PLAN.replace(
        "### TASK-001: Review model\n- complexity: 2\n",
        "### TASK-001: Review model\n- complexity: 2\n- covers: FR-001\n",
    );
    write(&dir.join("plan.md"), &plan);
    dir
}

#[test]
fn load_feature_reads_evidence_and_confirmations() {
    use plan_atlas::evidence::*;
    use plan_atlas::feature::coverage::ReqState;
    let tmp = tempfile::tempdir().unwrap();
    let dir = evidence_fixture(tmp.path());
    let tax = Taxonomy::embedded_default();

    let (f, plan) = load_feature(&tax, &dir).unwrap();
    assert_eq!(f.derived.coverage.requirements[0].state, ReqState::Claimed);
    assert!(f.evidence.is_empty());
    assert!(
        plan.unwrap()
            .warnings
            .iter()
            .all(|w| w.code != "invalid_evidence")
    );

    let file = completions_path(&dir.join("plan.md"), "PLAN-shop-003");
    append_completion(
        &file,
        &Completion {
            task: "TASK-001".into(),
            at: "2026-12-03T10:00:00+07:00".into(),
            via: Via::Mcp,
            covers: vec!["FR-001".into()],
            commits: vec![],
            checks: vec![CheckEvidence {
                command: "cargo test review".into(),
                result: CheckResult::Pass,
                observed_at: Some("2026-12-03T09:59:00+07:00".into()),
            }],
            edits_observed: 2,
            note: None,
        },
    )
    .unwrap();
    std::fs::OpenOptions::new()
        .append(true)
        .open(&file)
        .and_then(|mut f| std::io::Write::write_all(&mut f, b"{\"type\":\"completion\",\"ta\n"))
        .unwrap();
    let (f, plan) = load_feature(&tax, &dir).unwrap();
    let r = &f.derived.coverage.requirements[0];
    assert_eq!((r.id.as_str(), r.state), ("FR-001", ReqState::Verified));
    assert_eq!(r.tasks, ["TASK-001"]);
    assert_eq!(f.evidence.len(), 1);
    assert_eq!(f.evidence[0].task, "TASK-001");
    assert_eq!(f.evidence[0].level, TaskLevel::Verified);
    let plan = plan.unwrap();
    assert_eq!(
        plan.warnings
            .iter()
            .filter(|w| w.code == "invalid_evidence")
            .count(),
        1
    );

    // A confirmation, then its revocation.
    let conf = confirmations_path(&dir);
    append_confirmation(
        &conf,
        &Confirmation {
            requirement: "FR-001".into(),
            confirmed: true,
            at: "t".into(),
        },
    )
    .unwrap();
    let (f, _) = load_feature(&tax, &dir).unwrap();
    assert!(f.derived.coverage.requirements[0].confirmed);
    append_confirmation(
        &conf,
        &Confirmation {
            requirement: "FR-001".into(),
            confirmed: false,
            at: "t2".into(),
        },
    )
    .unwrap();
    let (f, _) = load_feature(&tax, &dir).unwrap();
    assert!(!f.derived.coverage.requirements[0].confirmed);
    assert_eq!(f.derived.coverage.counts.verified, 1);
}

#[test]
fn cached_feature_json_without_coverage_still_deserializes() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = evidence_fixture(tmp.path());
    let (f, _) = load_feature(&Taxonomy::embedded_default(), &dir).unwrap();
    let mut v = serde_json::to_value(&f).unwrap();
    v["derived"].as_object_mut().unwrap().remove("coverage");
    v.as_object_mut().unwrap().remove("evidence");
    let old: plan_atlas::feature::Feature = serde_json::from_value(v).unwrap();
    assert!(old.derived.coverage.requirements.is_empty());
    assert!(old.evidence.is_empty());
    let mut s = serde_json::to_value(f.summary(2, 1)).unwrap();
    s.as_object_mut().unwrap().remove("coverage");
    let summary: plan_atlas::feature::FeatureSummary = serde_json::from_value(s).unwrap();
    assert_eq!(summary.coverage, Default::default());
}

#[test]
fn summary_carries_coverage_counts() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = evidence_fixture(tmp.path());
    let (f, _) = load_feature(&Taxonomy::embedded_default(), &dir).unwrap();
    let s = f.summary(2, 1);
    assert_eq!(s.coverage, f.derived.coverage.counts);
    assert_eq!(s.coverage.claimed, 1);
}

// --- fix plans (spec-lineage §5.2) ---

/// A store over `root` (a plans root holding the fixture and fix plans), fully scanned.
fn scanned(root: &Path) -> plan_atlas::store::Store {
    let home = root.parent().unwrap().to_path_buf();
    let paths = plan_atlas::config::Paths::from_home(home);
    paths.ensure().unwrap();
    let tax = std::sync::Arc::new(Taxonomy::embedded_default());
    let store = plan_atlas::store::Store::open(&paths.db, tax.clone()).unwrap();
    let store = std::sync::Arc::new(store);
    plan_atlas::index::Indexer::new(paths, store.clone(), tax)
        .full_scan()
        .unwrap();
    std::sync::Arc::try_unwrap(store).ok().unwrap()
}

fn fix_md(id: &str, fixes: &str, statuses: &[&str]) -> String {
    let mut md = format!(
        "---\nid: {id}\nproject: shop\ntitle: Fix {id}\nfixes: [{fixes}]\n---\n## 04. Task Breakdown\n\n"
    );
    for (i, s) in statuses.iter().enumerate() {
        md.push_str(&format!(
            "### TASK-00{}: Fix\n- status: {s}\n\nBody.\n\n",
            i + 1
        ));
    }
    md
}

#[test]
fn feature_lists_its_fix_plans() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("plans");
    fixture(&root);
    write(
        &root.join("shop/fix-a.md"),
        &fix_md("PLAN-shop-021", "FEAT-shop-003/FR-001", &["done", "todo"]),
    );
    write(
        &root.join("shop/fix-b.md"),
        &fix_md("PLAN-shop-009", "FEAT-shop-003/FR-001", &["done"]),
    );
    let store = scanned(&root);
    let f = store.get_feature("FEAT-shop-003").unwrap().unwrap();
    let ids: Vec<&str> = f.fix_plans.iter().map(|p| p.plan_id.as_str()).collect();
    assert_eq!(ids, ["PLAN-shop-009", "PLAN-shop-021"]);
    let a = &f.fix_plans[1];
    assert_eq!((a.done, a.total), (1, 2));
    assert_eq!(a.title, "Fix PLAN-shop-021");
    assert_eq!(a.fixes, ["FEAT-shop-003/FR-001"]);
    let r = &f.derived.coverage.requirements[0];
    assert_eq!(r.fix_plans, ["PLAN-shop-009", "PLAN-shop-021"]);
    assert_eq!(r.state, plan_atlas::feature::coverage::ReqState::Planned);
    // The main plan's evidence only.
    assert!(f.evidence.iter().all(|e| !e.task.contains('/')));
}

#[test]
fn fix_plan_pointing_at_a_removed_requirement_is_ignored_for_coverage() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("plans");
    fixture(&root);
    write(
        &root.join("shop/fix.md"),
        &fix_md("PLAN-shop-021", "FEAT-shop-003/FR-404", &["todo"]),
    );
    let store = scanned(&root);
    let f = store.get_feature("FEAT-shop-003").unwrap().unwrap();
    // Listed on the feature, but no requirement is affected.
    assert_eq!(f.fix_plans.len(), 1);
    let r = &f.derived.coverage.requirements[0];
    assert!(r.fix_plans.is_empty());
    let (plain, _) = load_feature(
        &Taxonomy::embedded_default(),
        &root.join("shop/003-product-reviews"),
    )
    .unwrap();
    assert_eq!(f.derived.coverage, plain.derived.coverage);
    let plan = store.get_plan("PLAN-shop-021").unwrap().unwrap();
    assert!(plan.warnings.iter().any(|w| w.code == "invalid_fixes"));
}
