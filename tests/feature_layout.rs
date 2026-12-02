use std::fs;
use std::path::Path;

use plan_atlas::feature::layout::{FileKind, classify, feature_dir_of, is_feature_dir_name};

fn touch(root: &Path, rel: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, "x").unwrap();
}

#[test]
fn classify_table() {
    let t = tempfile::tempdir().unwrap();
    let r = t.path();
    touch(r, "p/003-x/spec.md");
    let c = |rel: &str| classify(r, &r.join(rel));
    assert_eq!(c("p/constitution.md"), Some(FileKind::Constitution));
    assert_eq!(c("p/a-plan.md"), Some(FileKind::Plan));
    assert_eq!(c("p/003-x/spec.md"), Some(FileKind::Spec));
    assert_eq!(c("p/003-x/plan.md"), Some(FileKind::Plan));
    assert_eq!(c("p/003-x/checklists/req.md"), Some(FileKind::Checklist));
    assert_eq!(c("p/003-x/research.md"), Some(FileKind::Doc));
    assert_eq!(c("p/003-x/deep/er/n.md"), Some(FileKind::Doc));
    assert_eq!(c("p/misc/a.md"), Some(FileKind::Plan));
    assert_eq!(c("p/unsorted/a.md"), Some(FileKind::Plan));
    assert_eq!(c("p/a.txt"), None);
    assert_eq!(c("p/.hidden/a.md"), None);
    assert_eq!(c("p/.a.md"), None);
    assert_eq!(classify(r, Path::new("/elsewhere/a.md")), None);
    assert_eq!(
        feature_dir_of(r, &r.join("p/003-x/checklists/req.md")),
        Some(r.join("p/003-x"))
    );
    assert_eq!(feature_dir_of(r, &r.join("p/a-plan.md")), None);
}

#[test]
fn numbered_dir_without_spec_stays_plans() {
    let t = tempfile::tempdir().unwrap();
    let r = t.path();
    touch(r, "p/003-x/a.md");
    assert_eq!(classify(r, &r.join("p/003-x/a.md")), Some(FileKind::Plan));
    assert_eq!(feature_dir_of(r, &r.join("p/003-x/a.md")), None);
}

#[test]
fn feature_dir_name() {
    assert!(is_feature_dir_name("003-product-reviews"));
    for bad in ["03-x", "003_x", "003-", "003-Ab", "003--x", "003-x-"] {
        assert!(!is_feature_dir_name(bad), "{bad}");
    }
}
