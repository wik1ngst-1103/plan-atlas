use plan_atlas::lineage::{ReqRef, fixes_target, parse_req_ref};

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
