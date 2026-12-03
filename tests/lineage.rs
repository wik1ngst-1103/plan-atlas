use plan_atlas::feature::{Requirement, SpecChange};
use plan_atlas::lineage::{
    ReqRef, diff_requirements, fixes_target, parse_req_ref, requirement_changed_at,
};

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn parses_a_requirement_reference() {
    assert_eq!(
        parse_req_ref("FEAT-shop-003/FR-002"),
        Some(ReqRef {
            feature_id: "FEAT-shop-003".into(),
            req: "FR-002".into()
        })
    );
}

#[test]
fn rejects_malformed_references() {
    for bad in ["FR-002", "FEAT-shop-003/", "a/b/c", "../x/FR-1", ""] {
        assert_eq!(parse_req_ref(bad), None, "{bad:?}");
    }
}

#[test]
fn fixes_target_requires_one_feature() {
    assert_eq!(
        fixes_target(&s(&["FEAT-shop-003/FR-001", "FEAT-shop-003/SC-002"])),
        Some("FEAT-shop-003".to_string())
    );
    assert_eq!(
        fixes_target(&s(&["FEAT-shop-003/FR-001", "FEAT-shop-004/FR-001"])),
        None
    );
    assert_eq!(fixes_target(&[]), None);
}

fn reqs(list: &[(&str, &str)]) -> Vec<Requirement> {
    list.iter()
        .map(|(id, text)| Requirement {
            id: id.to_string(),
            text: text.to_string(),
        })
        .collect()
}

#[test]
fn diff_classifies_added_removed_changed() {
    let old = reqs(&[("FR-001", "a"), ("FR-002", "b"), ("FR-003", "c")]);
    let new = reqs(&[
        ("FR-001", "a"),
        ("FR-003", "c, but less"),
        ("FR-007", "new"),
        ("SC-001", "s"),
    ]);
    let (added, removed, changed) = diff_requirements(&old, &new);
    assert_eq!(added, ["FR-007", "SC-001"]);
    assert_eq!(removed, ["FR-002"]);
    assert_eq!(changed, ["FR-003"]);
}

#[test]
fn diff_ignores_order_and_whitespace() {
    let old = reqs(&[
        ("FR-001", "Shoppers post a review."),
        ("FR-002", "At most 2000 chars."),
    ]);
    let new = reqs(&[
        ("FR-002", "  At most 2000 chars.	"),
        ("FR-001", " Shoppers post a review. "),
    ]);
    let (added, removed, changed) = diff_requirements(&old, &new);
    assert!(added.is_empty() && removed.is_empty() && changed.is_empty());
}

fn change(at: &str, changed: &[&str]) -> SpecChange {
    SpecChange {
        at: at.into(),
        reason: "r".into(),
        added: vec![],
        removed: vec![],
        changed: changed.iter().map(|s| s.to_string()).collect(),
    }
}

#[test]
fn changed_at_keeps_the_latest_time_per_requirement() {
    let changes = [
        change("2026-12-05T09:00:00+07:00", &["FR-001", "FR-002"]),
        // Later instant, earlier wall-clock text: compared as times.
        change("2026-12-05T03:00:00+00:00", &["FR-001"]),
        change("2026-12-04T09:00:00+07:00", &["FR-002"]),
    ];
    let at = requirement_changed_at(&changes);
    assert_eq!(at["FR-001"], "2026-12-05T03:00:00+00:00");
    assert_eq!(at["FR-002"], "2026-12-05T09:00:00+07:00");
    assert_eq!(at.len(), 2);
}

#[test]
fn re_added_requirement_gets_a_change_time() {
    // FR-002 removed, then added back with new text: evidence recorded before
    // it was added cannot prove the new text.
    let mut removed = change("2026-12-05T09:00:00+07:00", &[]);
    removed.removed = vec!["FR-002".into()];
    let mut added = change("2026-12-06T09:00:00+07:00", &[]);
    added.added = vec!["FR-002".into()];
    let at = requirement_changed_at(&[removed, added]);
    assert_eq!(at["FR-002"], "2026-12-06T09:00:00+07:00");
}
