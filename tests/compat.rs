//! Stores written by earlier versions still load (spec-lineage §2, §10):
//! a flat plan linked to no spec, a feature without `kind` / `changes`, and
//! evidence files from the Evidence release.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;

use plan_atlas::config::Paths;
use plan_atlas::feature::FeatureKind;
use plan_atlas::index::Indexer;
use plan_atlas::store::Store;
use plan_atlas::taxonomy::Taxonomy;
use serde_json::{Value, json};

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// One MCP `tools/call` against `plan-atlas mcp` with `home` as PLAN_ATLAS_HOME.
fn mcp_call(home: &Path, name: &str, args: Value) -> (bool, Value) {
    let mut child = Command::new(assert_cmd::cargo::cargo_bin("plan-atlas"))
        .arg("mcp")
        .env("PLAN_ATLAS_HOME", home)
        .current_dir(home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let msgs = [
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": { "name": "test", "version": "0" } } }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": { "name": name, "arguments": args } }),
    ];
    for m in msgs {
        writeln!(stdin, "{m}").unwrap();
    }
    stdin.flush().unwrap();
    let resp = loop {
        let line = lines.next().expect("no response").unwrap();
        let v: Value = serde_json::from_str(&line).unwrap();
        if v["id"] == 2 {
            break v;
        }
    };
    let _ = child.kill();
    let _ = child.wait();
    let result = &resp["result"];
    let text = result["content"][0]["text"].as_str().unwrap_or_default();
    let body = serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.into()));
    (result["isError"].as_bool().unwrap_or(false), body)
}

#[test]
fn stores_from_earlier_versions_load() {
    let t = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(t.path().to_path_buf());
    paths.ensure().unwrap();
    let shop = paths.plans.join("shop");

    // A flat plan linked to no spec, as `create_plan` wrote it before.
    write(
        &shop,
        "2026-11-20-old-plan.md",
        "---\nid: PLAN-shop-001\nproject: shop\ntitle: Old plan\ncreated: 2026-11-20\n---\n\
         ## 01. Overview\n\nOld.\n\n## 04. Task Breakdown\n\n### TASK-001: Old task\n\
         - complexity: 2\n- status: done\n",
    );
    write(
        &shop,
        "evidence/PLAN-shop-001.jsonl",
        "{\"type\":\"completion\",\"task\":\"TASK-001\",\"at\":\"2026-11-21T10:00:00+07:00\",\
         \"via\":\"mcp\",\"commits\":[{\"sha\":\"deadbeefdeadbeefdeadbeefdeadbeefdeadbeef\",\
         \"verified\":true}]}\n",
    );

    // A feature from the Evidence release: no `kind`, no `changes`.
    write(
        &shop,
        "003-reviews/spec.md",
        "---\nid: FEAT-shop-003\nproject: shop\nfeature: 003-reviews\ntitle: Reviews\n\
         status: active\ncreated: 2026-11-25\ntrack:\n  proposed: []\n  confirmed: true\n---\n\
         # Spec: Reviews\n\n## Requirements\n- **FR-001**: Users can post a review.\n\
         - **FR-002**: Reviews are limited to 2000 characters.\n",
    );
    write(
        &shop,
        "003-reviews/plan.md",
        "---\nid: PLAN-shop-103\nproject: shop\ntitle: Reviews plan\nfeature: 003-reviews\n\
         created: 2026-11-25\n---\n## 04. Task Breakdown\n\n### TASK-001: Post a review\n\
         - status: done\n- covers: [FR-001]\n\n### TASK-002: Limit length\n- status: todo\n\
         - covers: [FR-002]\n",
    );
    write(
        &shop,
        "003-reviews/evidence/PLAN-shop-103.jsonl",
        "{\"type\":\"completion\",\"task\":\"TASK-001\",\"at\":\"2026-11-26T10:00:00+07:00\",\
         \"via\":\"mcp\",\"covers\":[\"FR-001\"],\"checks\":[{\"command\":\"cargo test\",\
         \"result\":\"pass\",\"observed_at\":\"2026-11-26T09:59:00+07:00\"}]}\n",
    );
    write(
        &shop,
        "003-reviews/evidence/confirmations.jsonl",
        "{\"type\":\"confirmation\",\"requirement\":\"FR-002\",\"confirmed\":false,\"at\":\"2026-11-27T10:00:00+07:00\"}\n",
    );

    let tax = Arc::new(Taxonomy::embedded_default());
    let store = Arc::new(Store::open(&paths.db, tax.clone()).unwrap());
    let report = Indexer::new(paths.clone(), store.clone(), tax)
        .full_scan()
        .expect("full scan of an older store");
    assert_eq!(report.indexed, 2, "{report:?}");
    assert_eq!(report.features, 1, "{report:?}");
    assert!(
        !report.warnings.iter().any(|w| w.contains(": invalid_")),
        "{report:?}"
    );

    let feature = store
        .get_feature("FEAT-shop-003")
        .unwrap()
        .expect("feature");
    assert_eq!(feature.meta.kind, FeatureKind::Feature);
    assert!(feature.meta.changes.is_empty());
    let state = |id: &str| {
        let row = feature
            .derived
            .coverage
            .requirements
            .iter()
            .find(|c| c.id == id)
            .unwrap();
        serde_json::to_value(row.state).unwrap()
    };
    assert_eq!(state("FR-001"), json!("verified"));
    assert_eq!(state("FR-002"), json!("planned"));

    let old = store.get_plan("PLAN-shop-001").unwrap().expect("old plan");
    assert!(old.fixes.is_empty());
    drop(store);

    let edited = "---\ntitle: Old plan, edited\n---\n## 01. Overview\n\nOld.\n\n\
                  ## 04. Task Breakdown\n\n### TASK-001: Old task\n- complexity: 2\n\
                  - status: done\n";
    let (err, out) = mcp_call(
        t.path(),
        "update_plan",
        json!({ "plan_id": "PLAN-shop-001", "markdown": edited }),
    );
    assert!(!err, "{out}");
    assert_eq!(out["plan_id"], "PLAN-shop-001");
    let text = std::fs::read_to_string(shop.join("2026-11-20-old-plan.md")).unwrap();
    assert!(text.contains("title: Old plan, edited"), "{text}");
    assert!(!text.contains("fixes"), "{text}");
}
