use std::fs;

use plan_atlas::feature::{
    ChecklistError, ConvergeRound, FeatureMeta, FeatureStatus, OptStep, Track, append_checklist,
    feature_dir_name, next_feature_number, set_checklist_item, with_spec_frontmatter,
};

#[test]
fn toggle_only_real_line() {
    let src =
        "# C\r\n```\r\n- [ ] CHK001 fenced\r\n```\r\n- [ ] CHK001 real\r\n- [ ] CHK002 other\r\n";
    let out = set_checklist_item(src.as_bytes(), "CHK001", true).unwrap();
    let want =
        "# C\r\n```\r\n- [ ] CHK001 fenced\r\n```\r\n- [x] CHK001 real\r\n- [ ] CHK002 other\r\n";
    assert_eq!(String::from_utf8(out).unwrap(), want);
    let back = set_checklist_item(want.as_bytes(), "CHK001", false).unwrap();
    assert_eq!(String::from_utf8(back).unwrap(), src);
}

#[test]
fn toggle_unknown_errors() {
    let r = set_checklist_item(b"- [ ] CHK001 a\n", "CHK009", true);
    assert!(matches!(r, Err(ChecklistError::ItemNotFound(ref s)) if s == "CHK009"));
    let r = set_checklist_item(b"```\n- [ ] CHK001 a\n```\n", "CHK001", true);
    assert!(matches!(r, Err(ChecklistError::ItemNotFound(_))));
}

#[test]
fn append_continues_numbering() {
    let existing = "# Checklist\n\n## UX\n- [x] CHK001 a\n- [ ] CHK002 b\n";
    let new = "## Security\n- [ ] CHK001 c\n- [ ] CHK002 d\n";
    let out = append_checklist(Some(existing), new);
    assert!(out.starts_with(existing));
    assert!(out.contains("## Security"));
    assert!(out.contains("- [ ] CHK003 c"));
    assert!(out.contains("- [ ] CHK004 d"));
    let fresh = append_checklist(None, "## A\n- [ ] CHK007 x\n- [ ] CHK009 y\n");
    assert!(fresh.contains("- [ ] CHK001 x") && fresh.contains("- [ ] CHK002 y"));
}

#[test]
fn frontmatter_keeps_track() {
    let meta = FeatureMeta {
        id: "FEAT-shop-001".into(),
        project: "shop".into(),
        feature: "001-a".into(),
        title: "A".into(),
        kind: Default::default(),
        status: FeatureStatus::Active,
        created: Some("2026-12-02".into()),
        track: Track {
            proposed: vec![OptStep::Clarify],
            confirmed: true,
            ..Track::default()
        },
        converge: vec![ConvergeRound {
            round: 1,
            gaps: 2,
            unverified: 0,
            at: "t".into(),
        }],
        changes: vec![],
    };
    let md = "---\ntitle: Mine\nextra: keep\nid: old\n---\n# Body\n";
    let out = with_spec_frontmatter(md, &meta).unwrap();
    assert!(out.ends_with("---\n# Body\n"));
    assert!(out.contains("title: Mine") && out.contains("extra: keep"));
    assert!(out.contains("id: FEAT-shop-001") && !out.contains("id: old"));
    assert!(out.contains("status: active") && out.contains("confirmed: true"));
    assert!(out.contains("round: 1"));
    let bare = with_spec_frontmatter("# Body\n", &meta).unwrap();
    assert!(bare.starts_with("---\n") && bare.contains("title: A"));
}

#[test]
fn next_number_skips_non_features() {
    let d = tempfile::tempdir().unwrap();
    for (n, spec) in [
        ("001-a", true),
        ("007-b", true),
        ("009-c", false),
        ("notes", true),
    ] {
        fs::create_dir(d.path().join(n)).unwrap();
        if spec {
            fs::write(d.path().join(n).join("spec.md"), "x").unwrap();
        }
    }
    assert_eq!(next_feature_number(d.path()), 8);
    let e = tempfile::tempdir().unwrap();
    assert_eq!(next_feature_number(e.path()), 1);
}

#[test]
fn dir_name() {
    assert_eq!(
        feature_dir_name(3, "Product reviews for shop now"),
        "003-product-reviews-for-shop"
    );
    assert_eq!(feature_dir_name(12, "!!!"), "012-feature");
}

#[test]
fn append_keeps_title_on_first_write_only() {
    let new = "# Security Checklist: shop\n\n## A\n- [ ] CHK001 x\n";
    let first = append_checklist(None, new);
    assert!(first.starts_with("# Security Checklist: shop\n\n## A\n"));
    let more = append_checklist(Some(&first), "# Other\n## B\n- [ ] CHK001 y\n");
    assert!(more.starts_with(&first) && !more.contains("# Other"));
    assert!(more.contains("CHK002 y"));
}
