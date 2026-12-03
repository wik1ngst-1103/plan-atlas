use std::path::Path;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use plan_atlas::config::Paths;
use plan_atlas::events::LiveEvent;
use plan_atlas::index::Indexer;
use plan_atlas::plan::parse_plan;
use plan_atlas::server::{AppState, build_router};
use plan_atlas::store::Store;
use plan_atlas::taxonomy::Taxonomy;
use serde_json::Value;
use tempfile::TempDir;
use tokio::sync::broadcast;
use tower::ServiceExt;

const PORT: u16 = 7420;
const HOST: &str = "127.0.0.1:7420";

struct Env {
    _dir: TempDir,
    paths: Paths,
    state: AppState,
    app: Router,
}

fn env() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::from_home(dir.path().to_path_buf());
    paths.ensure().unwrap();
    let proj = paths.plans.join("auth-gateway");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plans/structured.md"),
        proj.join("2026-11-20-jwt.md"),
    )
    .unwrap();
    let tax = Arc::new(Taxonomy::embedded_default());
    let store = Arc::new(Store::open(&paths.db, tax.clone()).unwrap());
    Indexer::new(paths.clone(), store.clone(), tax.clone())
        .full_scan()
        .unwrap();
    let (live, _) = broadcast::channel(16);
    let state = AppState {
        store,
        paths: Arc::new(paths.clone()),
        tax,
        live,
        port: PORT,
    };
    let app = build_router(state.clone());
    Env {
        _dir: dir,
        paths,
        state,
        app,
    }
}

fn req(method: &str, uri: &str) -> axum::http::request::Builder {
    Request::builder()
        .method(method)
        .uri(uri)
        .header("host", HOST)
}

async fn call(app: &Router, r: Request<Body>) -> (StatusCode, Value) {
    let resp = app.clone().oneshot(r).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let v = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, v)
}

const PLAN: &str = "PLAN-auth-gateway-001";

#[tokio::test]
async fn health_ok() {
    let e = env();
    let (st, v) = call(
        &e.app,
        req("GET", "/api/health").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["app"], "plan-atlas");
    assert!(v["version"].is_string());
}

#[tokio::test]
async fn localhost_host_accepted_case_insensitive() {
    let e = env();
    let r = Request::builder()
        .uri("/api/health")
        .header("host", "LocalHost:7420")
        .body(Body::empty())
        .unwrap();
    assert_eq!(call(&e.app, r).await.0, StatusCode::OK);
}

#[tokio::test]
async fn bad_host_forbidden() {
    let e = env();
    for host in ["evil.com:7420", "127.0.0.1:9999", "127.0.0.1"] {
        let r = Request::builder()
            .uri("/api/health")
            .header("host", host)
            .body(Body::empty())
            .unwrap();
        let (st, v) = call(&e.app, r).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{host}");
        assert!(v["error"].is_string());
    }
    let r = Request::builder()
        .uri("/api/health")
        .body(Body::empty())
        .unwrap();
    assert_eq!(call(&e.app, r).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn patch_status_updates_file_and_db() {
    let e = env();
    let mut rx = e.state.live.subscribe();
    let r = req("PATCH", &format!("/api/plans/{PLAN}/tasks/TASK-001"))
        .header("x-plan-atlas", "1")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"status":"done"}"#))
        .unwrap();
    let (st, v) = call(&e.app, r).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let t = v["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "TASK-001")
        .unwrap();
    assert_eq!(t["status"], "done");

    let file = e.paths.plans.join("auth-gateway/2026-11-20-jwt.md");
    assert!(
        std::fs::read_to_string(file)
            .unwrap()
            .contains("- status: done")
    );
    let db = e.state.store.get_plan(PLAN).unwrap().unwrap();
    assert_eq!(
        db.tasks.iter().find(|t| t.id == "TASK-001").unwrap().status,
        plan_atlas::plan::TaskStatus::Done
    );
    match rx.try_recv().unwrap() {
        LiveEvent::TaskStatus {
            plan_id, task_id, ..
        } => assert_eq!((plan_id.as_str(), task_id.as_str()), (PLAN, "TASK-001")),
        other => panic!("unexpected {other:?}"),
    }
}

#[tokio::test]
async fn patch_bad_inputs() {
    let e = env();
    let patch = |plan: &str, task: &str, body: &'static str| {
        req("PATCH", &format!("/api/plans/{plan}/tasks/{task}"))
            .header("x-plan-atlas", "1")
            .body(Body::from(body))
            .unwrap()
    };
    let (st, _) = call(&e.app, patch(PLAN, "TASK-001", r#"{"status":"bogus"}"#)).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = call(&e.app, patch(PLAN, "TASK-001", "nope")).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = call(&e.app, patch(PLAN, "TASK-999", r#"{"status":"done"}"#)).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) = call(
        &e.app,
        patch("PLAN-nope-001", "TASK-001", r#"{"status":"done"}"#),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn patch_without_header_forbidden() {
    let e = env();
    let r = req("PATCH", &format!("/api/plans/{PLAN}/tasks/TASK-001"))
        .body(Body::from(r#"{"status":"done"}"#))
        .unwrap();
    let (st, _) = call(&e.app, r).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let file = e.paths.plans.join("auth-gateway/2026-11-20-jwt.md");
    assert!(
        !std::fs::read_to_string(file)
            .unwrap()
            .contains("- status: done")
    );
}

const BOUNDARY: &str = "XPlanAtlasBoundary";

/// A `multipart/form-data` body: `files` parts (name, bytes) then text fields.
fn multipart(files: &[(&str, &[u8])], fields: &[(&str, &str)]) -> Vec<u8> {
    let mut b = Vec::new();
    for (name, bytes) in files {
        b.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"files\"; filename=\"{name}\"\r\nContent-Type: text/markdown\r\n\r\n"
            )
            .as_bytes(),
        );
        b.extend_from_slice(bytes);
        b.extend_from_slice(b"\r\n");
    }
    for (k, v) in fields {
        b.extend_from_slice(
            format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .as_bytes(),
        );
    }
    b.extend_from_slice(format!("--{BOUNDARY}--\r\n").as_bytes());
    b
}

fn upload(body: Vec<u8>, header: bool) -> Request<Body> {
    let mut r = req("POST", "/api/import").header(
        "content-type",
        format!("multipart/form-data; boundary={BOUNDARY}"),
    );
    if header {
        r = r.header("x-plan-atlas", "1");
    }
    r.body(Body::from(body)).unwrap()
}

#[tokio::test]
async fn import_upload_two_files() {
    let e = env();
    let body = multipart(
        &[
            ("plans/one.md", b"# One\n\nFirst.\n"),
            ("plans/deep/two.md", b"# Two\n"),
        ],
        &[],
    );
    let (st, v) = call(&e.app, upload(body, true)).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["imported"], 2);
    assert_eq!(v["skipped"], 0);
    assert_eq!(v["unsorted"], 2);
    assert_eq!(v["failed"], 0);
    let plans = v["plans"].as_array().unwrap();
    assert_eq!(plans.len(), 2);
    assert_eq!(plans[0]["id"], "PLAN-unsorted-001");
    assert_eq!(plans[0]["title"], "One");
    let text = std::fs::read_to_string(e.paths.unsorted.join("one.md")).unwrap();
    assert!(text.contains("imported_from: upload:plans/one.md"));
    // Indexed right away, so the returned ids open.
    let (st, _) = call(
        &e.app,
        req("GET", "/api/plans/PLAN-unsorted-001")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    // Same upload again: skipped.
    let body = multipart(&[("plans/one.md", b"# One\n\nFirst.\n")], &[]);
    let (_, v) = call(&e.app, upload(body, true)).await;
    assert_eq!(
        (v["imported"].as_u64(), v["skipped"].as_u64()),
        (Some(0), Some(1))
    );
}

#[tokio::test]
async fn import_upload_honours_project() {
    let e = env();
    let body = multipart(&[("x.md", b"# X\n")], &[("project", "NS Video")]);
    let (st, v) = call(&e.app, upload(body, true)).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["unsorted"], 0);
    assert_eq!(v["plans"][0]["project"], "ns-video");
    assert!(e.paths.plans.join("ns-video/x.md").is_file());
}

#[tokio::test]
async fn import_upload_without_header_forbidden() {
    let e = env();
    let body = multipart(&[("x.md", b"# X\n")], &[]);
    let (st, _) = call(&e.app, upload(body, false)).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    assert!(!e.paths.unsorted.join("x.md").exists());
}

#[tokio::test]
async fn import_upload_rejects_non_md() {
    let e = env();
    let body = multipart(&[("ok.md", b"# Ok\n"), ("evil.sh", b"rm -rf /\n")], &[]);
    let (st, v) = call(&e.app, upload(body, true)).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert!(v["error"].as_str().unwrap().contains("evil.sh"), "{v}");
    // All or nothing: nothing was written.
    assert!(!e.paths.unsorted.join("ok.md").exists());
}

#[tokio::test]
async fn import_upload_rejects_oversize_and_empty() {
    let e = env();
    let big = vec![b'a'; 2 * 1024 * 1024 + 1];
    let body = multipart(&[("big.md", &big)], &[]);
    let (st, v) = call(&e.app, upload(body, true)).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert!(v["error"].is_string());
    assert!(!e.paths.unsorted.join("big.md").exists());

    let (st, v) = call(&e.app, upload(multipart(&[], &[]), true)).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert!(v["error"].is_string());

    // Too many files.
    let many: Vec<(String, &[u8])> = (0..201)
        .map(|i| (format!("p{i}.md"), b"# P\n" as &[u8]))
        .collect();
    let refs: Vec<(&str, &[u8])> = many.iter().map(|(n, b)| (n.as_str(), *b)).collect();
    let (st, _) = call(&e.app, upload(multipart(&refs, &[]), true)).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Over the 20 MB total, each file under 2 MB.
    let chunk = vec![b'a'; 2 * 1024 * 1024 - 100];
    let many: Vec<String> = (0..11).map(|i| format!("c{i}.md")).collect();
    let refs: Vec<(&str, &[u8])> = many.iter().map(|n| (n.as_str(), &chunk[..])).collect();
    let (st, v) = call(&e.app, upload(multipart(&refs, &[]), true)).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{v}");
}

#[tokio::test]
async fn unknown_plan_404() {
    let e = env();
    let (st, v) = call(
        &e.app,
        req("GET", "/api/plans/PLAN-x-999")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert!(v["error"].is_string());
}

#[tokio::test]
async fn read_endpoints() {
    let e = env();
    for uri in [
        "/api/projects",
        "/api/plans?project=auth-gateway",
        "/api/tasks?tag=domain/security",
        "/api/graph",
        &format!("/api/plans/{PLAN}"),
    ] {
        let (st, _) = call(&e.app, req("GET", uri).body(Body::empty()).unwrap()).await;
        assert_eq!(st, StatusCode::OK, "{uri}");
    }
}

#[tokio::test]
async fn plan_detail_includes_relations_and_summaries_include_tasks() {
    let e = env();
    let other = e
        .paths
        .plans
        .join("auth-gateway")
        .join("2026-11-24-audit.md");
    std::fs::write(
        &other,
        "---\nid: PLAN-auth-gateway-002\nproject: auth-gateway\ntitle: Audit log\nrelated:\n  - { to: PLAN-auth-gateway-001, type: depends_on }\n---\n## 04. Task Breakdown\n",
    )
    .unwrap();
    e.state
        .store
        .upsert_plan(&parse_plan(&std::fs::read(&other).unwrap(), &other))
        .unwrap();

    let (st, v) = call(
        &e.app,
        req("GET", &format!("/api/plans/{PLAN}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["id"], PLAN); // plan fields stay at the top level
    assert!(v["sections"].is_array());
    assert_eq!(
        v["incoming"],
        serde_json::json!([{ "from_id": "PLAN-auth-gateway-002", "from_title": "Audit log", "kind": "depends_on" }])
    );
    assert_eq!(v["outgoing_titles"], serde_json::json!({})); // PLAN-auth-gateway-000 is not indexed

    let (_, v) = call(
        &e.app,
        req("GET", "/api/plans?project=auth-gateway")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    let p1 = v
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == PLAN)
        .unwrap();
    assert_eq!(
        p1["tasks"][1],
        serde_json::json!({ "id": "TASK-002", "name": "Token refresh", "status": "in_progress" })
    );
    assert!(p1["tasks"][0].get("body_md").is_none());
}

#[tokio::test]
async fn topics_use_locale_labels() {
    let e = env();
    let (_, en) = call(
        &e.app,
        req("GET", "/api/topics").body(Body::empty()).unwrap(),
    )
    .await;
    let (_, vi) = call(
        &e.app,
        req("GET", "/api/topics?locale=vi")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    let find = |v: &Value| {
        v.as_array()
            .unwrap()
            .iter()
            .find(|t| t["tag"] == "domain/security")
            .cloned()
            .expect("security topic")
    };
    let (a, b) = (find(&en), find(&vi));
    let info = &e.state.tax.tags["domain/security"];
    assert_eq!(a["label"], info.label_en.as_str());
    assert_eq!(b["label"], info.label_vi.as_str());
    assert_eq!(a["group"], info.group.as_str());
    assert!(a["plans"].as_u64().unwrap() >= 1);
}

#[tokio::test]
async fn search_endpoint_groups_results() {
    let e = env();
    let (st, v) = call(
        &e.app,
        req("GET", "/api/search?q=jwt&limit=5")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    for k in ["plans", "tasks", "topics"] {
        assert!(v[k].is_array(), "{k}");
    }
    assert!(!v["plans"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn path_traversal_rejected() {
    let e = env();
    let (st, _) = call(
        &e.app,
        req("GET", "/api/plans/..%2F..%2Fetc")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let r = req("PATCH", "/api/plans/..%2F..%2Fetc/tasks/TASK-001")
        .header("x-plan-atlas", "1")
        .body(Body::from(r#"{"status":"done"}"#))
        .unwrap();
    assert_eq!(call(&e.app, r).await.0, StatusCode::NOT_FOUND);

    // A plan whose DB path points outside paths.plans is never written.
    let outside = tempfile::tempdir().unwrap();
    let file = outside.path().join("evil.md");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plans/structured.md"),
        &file,
    )
    .unwrap();
    let mut plan = parse_plan(&std::fs::read(&file).unwrap(), &file);
    plan.id = "PLAN-evil-001".into();
    e.state.store.upsert_plan(&plan).unwrap();
    let r = req("PATCH", "/api/plans/PLAN-evil-001/tasks/TASK-001")
        .header("x-plan-atlas", "1")
        .body(Body::from(r#"{"status":"done"}"#))
        .unwrap();
    assert_eq!(call(&e.app, r).await.0, StatusCode::NOT_FOUND);
    assert!(
        !std::fs::read_to_string(&file)
            .unwrap()
            .contains("- status: done")
    );
}

#[tokio::test]
async fn stream_emits_named_events() {
    let e = env();
    let resp = e
        .app
        .clone()
        .oneshot(req("GET", "/api/stream").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.headers()["content-type"], "text/event-stream");
    e.state
        .live
        .send(LiveEvent::PlanChanged {
            plan_id: PLAN.into(),
        })
        .unwrap();
    let mut body = resp.into_body();
    let frame = body.frame().await.unwrap().unwrap().into_data().unwrap();
    let text = String::from_utf8(frame.to_vec()).unwrap();
    assert!(text.contains("event: plan_changed"), "{text}");
    assert!(text.contains(PLAN), "{text}");
}

#[tokio::test]
async fn activity_and_task_log_endpoints() {
    use plan_atlas::events::humanize;
    use plan_atlas::store::{EventKind, HookEvent, now_ms};
    let e = env();
    let store = &e.state.store;
    store.set_session_task("s1", PLAN, "TASK-001").unwrap();
    for (agent, role, file) in [
        ("main", "main", "/p/a.rs"),
        ("agent-1", "Explore", "/p/b.rs"),
    ] {
        store
            .insert_event(&HookEvent {
                at: now_ms(),
                session_id: "s1".into(),
                agent_id: agent.into(),
                role: role.into(),
                kind: EventKind::PreTool,
                tool: Some("Read".into()),
                step: Some(humanize("Read", &serde_json::json!({ "file_path": file }))),
                ok: None,
                cmd_hash: None,
            })
            .unwrap();
    }

    let (st, v) = call(
        &e.app,
        req("GET", "/api/activity").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v.as_array().unwrap().len(), 1, "{v}");
    assert_eq!(v[0]["plan_id"], PLAN);
    assert_eq!(v[0]["task_id"], "TASK-001");
    let agents = v[0]["agents"].as_array().unwrap();
    assert_eq!(agents.len(), 2);
    assert_eq!(agents[1]["role"], "Explore");
    assert_eq!(agents[1]["model"], Value::Null);
    assert_eq!(agents[1]["step"]["text_vi"], "đọc b.rs");
    assert_eq!(agents[1]["step"]["icon"], "📖");
    assert!(agents[1]["at"].is_i64());

    let uri = format!("/api/plans/{PLAN}/tasks/TASK-001/log?limit=1");
    let (st, v) = call(&e.app, req("GET", &uri).body(Body::empty()).unwrap()).await;
    assert_eq!(st, StatusCode::OK);
    let log = v.as_array().unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0]["role"], "Explore", "newest first");
    assert_eq!(log[0]["step"]["text_en"], "read b.rs");

    let (st, v) = call(
        &e.app,
        req(
            "GET",
            &format!("/api/plans/{PLAN}/tasks/TASK-001/log?limit=100000"),
        )
        .body(Body::empty())
        .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v.as_array().unwrap().len(), 2);

    let (st, _) = call(
        &e.app,
        req("GET", "/api/plans/bad%20id/tasks/TASK-001/log")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn non_api_get_serves_spa_and_guards_hold() {
    let e = env();
    let resp = e
        .app
        .clone()
        .oneshot(req("GET", "/plans/x").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    assert!(String::from_utf8_lossy(&bytes).contains("<title>Plan Atlas</title>"));
    let (status, _) = call(&e.app, req("GET", "/api/nope").body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let bad_host = Request::builder()
        .uri("/")
        .header("host", "evil.example:7420")
        .body(Body::empty())
        .unwrap();
    let (status, _) = call(&e.app, bad_host).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[test]
fn index_ready_event_serializes_with_type_tag() {
    let v = serde_json::to_value(LiveEvent::IndexReady).unwrap();
    assert_eq!(v, serde_json::json!({ "type": "index_ready" }));
}

#[test]
fn activity_changed_event_serializes_with_type_tag() {
    let v = serde_json::to_value(LiveEvent::ActivityChanged).unwrap();
    assert_eq!(v, serde_json::json!({ "type": "activity_changed" }));
}

const FEAT_SPEC: &str = "# Feature Specification: Reviews\n\n## User Scenarios\n\nText.\n";

fn make_feature(e: &Env) -> (String, std::path::PathBuf) {
    let f = plan_atlas::feature::ops::create_feature_op(
        &e.state.store,
        &e.state.tax,
        &e.paths,
        "shop",
        "Reviews",
        None,
        FEAT_SPEC,
        Some("# Requirements\n- [ ] CHK001 No implementation details\n"),
        plan_atlas::feature::FeatureKind::Feature,
        "2026-12-02",
    )
    .unwrap();
    (f.meta.id, f.dir)
}

fn patch_json(uri: &str, body: &str, header: bool) -> Request<Body> {
    let mut b = req("PATCH", uri).header("content-type", "application/json");
    if header {
        b = b.header("x-plan-atlas", "1");
    }
    b.body(Body::from(body.to_string())).unwrap()
}

#[tokio::test]
async fn feature_read_endpoints() {
    let e = env();
    let (id, _) = make_feature(&e);
    let (st, v) = call(
        &e.app,
        req("GET", "/api/features").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v[0]["id"], id.as_str());
    let (_, v) = call(
        &e.app,
        req("GET", "/api/features?project=other")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(v.as_array().unwrap().len(), 0);
    let (st, v) = call(
        &e.app,
        req("GET", &format!("/api/features/{id}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["feature"]["meta"]["id"], id.as_str());
    assert!(v["plan"].is_null());
    let (st, v) = call(
        &e.app,
        req("GET", "/api/projects/shop/constitution")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(v["markdown"].is_null());
    let (st, _) = call(
        &e.app,
        req("GET", "/api/plans?standalone=1")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
}

#[tokio::test]
async fn patch_checklist_updates_file() {
    let e = env();
    let (id, dir) = make_feature(&e);
    let (st, v) = call(
        &e.app,
        patch_json(
            &format!("/api/features/{id}/checklists/requirements/CHK001"),
            r#"{"checked":true}"#,
            true,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["meta"]["id"], id.as_str());
    let text = std::fs::read_to_string(dir.join("checklists/requirements.md")).unwrap();
    assert!(text.contains("- [x] CHK001"), "{text}");
}

#[tokio::test]
async fn patch_track_confirms() {
    let e = env();
    let (id, _) = make_feature(&e);
    let (st, v) = call(
        &e.app,
        patch_json(
            &format!("/api/features/{id}/track"),
            r#"{"proposed":["clarify","checklist"],"confirmed":true}"#,
            true,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["meta"]["track"]["confirmed"], true);
    assert_eq!(
        v["meta"]["track"]["proposed"],
        serde_json::json!(["clarify", "checklist"])
    );
    assert!(v["meta"]["track"]["confirmed_at"].is_string());
}

#[tokio::test]
async fn feature_patch_without_header_forbidden() {
    let e = env();
    let (id, _) = make_feature(&e);
    let (st, _) = call(
        &e.app,
        patch_json(
            &format!("/api/features/{id}/checklists/requirements/CHK001"),
            r#"{"checked":true}"#,
            false,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, _) = call(
        &e.app,
        patch_json(
            &format!("/api/features/{id}/track"),
            r#"{"proposed":[],"confirmed":true}"#,
            false,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn unknown_feature_404() {
    let e = env();
    let (st, _) = call(
        &e.app,
        req("GET", "/api/features/FEAT-nope-001")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) = call(
        &e.app,
        patch_json(
            "/api/features/FEAT-nope-001/track",
            r#"{"proposed":[],"confirmed":true}"#,
            true,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn doc_path_outside_feature_404() {
    let e = env();
    let (id, _) = make_feature(&e);
    for p in [
        "../../etc/passwd",
        "spec.md",
        "checklists/requirements.md",
        "",
    ] {
        let (st, _) = call(
            &e.app,
            req("GET", &format!("/api/features/{id}/doc?path={p}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{p}");
    }
}

#[tokio::test]
async fn patch_track_keeps_all_reasons() {
    let e = env();
    let (id, _) = make_feature(&e);
    let reasons: std::collections::BTreeMap<String, String> = [
        ("clarify", "two open questions"),
        ("checklist", "auth-heavy feature"),
        ("analyze", "only 3 tasks"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    plan_atlas::feature::ops::set_track_op(
        &e.state.store,
        &e.state.tax,
        &e.paths,
        &id,
        vec![
            plan_atlas::feature::OptStep::Clarify,
            plan_atlas::feature::OptStep::Checklist,
        ],
        reasons.clone(),
        false,
        "2026-12-02",
    )
    .unwrap();
    // The user turns checklist off and confirms.
    let (st, v) = call(
        &e.app,
        patch_json(
            &format!("/api/features/{id}/track"),
            r#"{"proposed":["clarify"],"confirmed":true}"#,
            true,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        v["meta"]["track"]["reasons"],
        serde_json::to_value(&reasons).unwrap()
    );
    let checklist = v["derived"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["step"] == "checklist")
        .unwrap();
    assert_eq!(checklist["state"], "skipped");
    assert_eq!(checklist["reason"], "auth-heavy feature");
}

// --- evidence and confirmation (spec §9.3) ---

const COV_SPEC: &str = "# Feature Specification: Reviews

## Requirements
- **FR-001**: Shoppers can post a review.
- **SC-001**: 90% finish in under 2 minutes.
";

const COV_PLAN: &str = "---
id: PLAN-shop-002
project: shop
title: Reviews plan
feature: 001-reviews
---
## 04. Task Breakdown

### TASK-001: Review model
- complexity: 2
- status: todo
- covers: FR-001

Body.
";

/// A feature with two requirements; with `plan`, a plan whose TASK-001 covers FR-001.
fn make_cov_feature(e: &Env, plan: bool) -> (String, std::path::PathBuf) {
    let f = plan_atlas::feature::ops::create_feature_op(
        &e.state.store,
        &e.state.tax,
        &e.paths,
        "shop",
        "Reviews",
        None,
        COV_SPEC,
        None,
        plan_atlas::feature::FeatureKind::Feature,
        "2026-12-02",
    )
    .unwrap();
    if plan {
        let path = f.dir.join("plan.md");
        std::fs::write(&path, COV_PLAN).unwrap();
        plan_atlas::index::index_file(&e.state.store, &e.state.tax, &e.paths.plans, &path).unwrap();
    }
    (f.meta.id, f.dir)
}

fn get(uri: &str) -> Request<Body> {
    req("GET", uri).body(Body::empty()).unwrap()
}

fn req_state<'a>(v: &'a Value, id: &str) -> &'a Value {
    v["derived"]["coverage"]["requirements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == id)
        .unwrap_or_else(|| panic!("{id} missing in {v}"))
}

#[tokio::test]
async fn feature_detail_includes_coverage_and_evidence() {
    let e = env();
    let (id, _) = make_cov_feature(&e, true);
    let (st, _) = call(
        &e.app,
        patch_json(
            "/api/plans/PLAN-shop-002/tasks/TASK-001",
            r#"{"status":"done"}"#,
            true,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, v) = call(&e.app, get(&format!("/api/features/{id}"))).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let f = &v["feature"];
    assert_eq!(req_state(f, "FR-001")["state"], "claimed");
    assert_eq!(req_state(f, "SC-001")["state"], "uncovered");
    assert_eq!(f["derived"]["coverage"]["counts"]["claimed"], 1);
    assert_eq!(f["evidence"][0]["task"], "TASK-001");
    assert_eq!(f["evidence"][0]["level"], "claimed");
    assert_eq!(f["evidence"][0]["completion"]["via"], "web");
    let (_, list) = call(&e.app, get("/api/features")).await;
    assert_eq!(list[0]["coverage"]["claimed"], 1);
    assert_eq!(list[0]["coverage"]["uncovered"], 1);
}

#[tokio::test]
async fn plan_detail_includes_task_evidence() {
    let e = env();
    let (st, v) = call(&e.app, get(&format!("/api/plans/{PLAN}"))).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["evidence"], serde_json::json!([]));
    call(
        &e.app,
        patch_json(
            &format!("/api/plans/{PLAN}/tasks/TASK-001"),
            r#"{"status":"done"}"#,
            true,
        ),
    )
    .await;
    let (_, v) = call(&e.app, get(&format!("/api/plans/{PLAN}"))).await;
    let ev = v["evidence"].as_array().unwrap();
    assert_eq!(ev.len(), 1, "{v}");
    assert_eq!(ev[0]["task"], "TASK-001");
    assert_eq!(ev[0]["level"], "claimed");
    assert_eq!(ev[0]["completion"]["via"], "web");
    // The plain plan's evidence sits next to it.
    assert!(
        e.paths
            .plans
            .join("auth-gateway/evidence/PLAN-auth-gateway-001.jsonl")
            .is_file()
    );
}

#[tokio::test]
async fn confirming_a_requirement_marks_it_verified() {
    let e = env();
    let (id, _) = make_cov_feature(&e, true);
    let mut rx = e.state.live.subscribe();
    let (st, v) = call(
        &e.app,
        patch_json(
            &format!("/api/features/{id}/requirements/FR-001"),
            r#"{"confirmed":true}"#,
            true,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let r = req_state(&v["feature"], "FR-001");
    assert_eq!(r["state"], "verified");
    assert_eq!(r["confirmed"], true);
    assert_eq!(v["plan"]["id"], "PLAN-shop-002");
    match rx.try_recv().unwrap() {
        LiveEvent::FeatureChanged { feature_id } => assert_eq!(feature_id, id),
        other => panic!("unexpected {other:?}"),
    }
}

#[tokio::test]
async fn revoking_a_confirmation_restores_the_derived_state() {
    let e = env();
    let (id, _) = make_cov_feature(&e, true);
    let uri = format!("/api/features/{id}/requirements/FR-001");
    call(&e.app, patch_json(&uri, r#"{"confirmed":true}"#, true)).await;
    let (st, v) = call(&e.app, patch_json(&uri, r#"{"confirmed":false}"#, true)).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let r = req_state(&v["feature"], "FR-001");
    assert_eq!(r["state"], "planned");
    assert_eq!(r["confirmed"], false);
}

#[tokio::test]
async fn confirm_works_before_a_plan_exists() {
    let e = env();
    let (id, dir) = make_cov_feature(&e, false);
    let (st, v) = call(
        &e.app,
        patch_json(
            &format!("/api/features/{id}/requirements/SC-001"),
            r#"{"confirmed":true}"#,
            true,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(req_state(&v["feature"], "SC-001")["state"], "verified");
    assert!(v["plan"].is_null());
    assert!(dir.join("evidence/confirmations.jsonl").is_file());
}

#[tokio::test]
async fn confirm_unknown_requirement_is_404() {
    let e = env();
    let (id, dir) = make_cov_feature(&e, true);
    for uri in [
        format!("/api/features/{id}/requirements/FR-999"),
        "/api/features/FEAT-shop-404/requirements/FR-001".to_string(),
        format!("/api/features/{id}/requirements/..%2Fx"),
    ] {
        let (st, _) = call(&e.app, patch_json(&uri, r#"{"confirmed":true}"#, true)).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{uri}");
    }
    let (st, _) = call(
        &e.app,
        patch_json(
            &format!("/api/features/{id}/requirements/FR-001"),
            r#"{"confirmed":"yes"}"#,
            true,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert!(!dir.join("evidence").exists());
}

#[tokio::test]
async fn confirm_without_header_is_403() {
    let e = env();
    let (id, dir) = make_cov_feature(&e, true);
    let (st, _) = call(
        &e.app,
        patch_json(
            &format!("/api/features/{id}/requirements/FR-001"),
            r#"{"confirmed":true}"#,
            false,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    assert!(!dir.join("evidence").exists());
}

#[tokio::test]
async fn closing_a_task_from_the_web_is_claimed() {
    let e = env();
    let (id, _) = make_cov_feature(&e, true);
    let mut rx = e.state.live.subscribe();
    let (st, _) = call(
        &e.app,
        patch_json(
            "/api/plans/PLAN-shop-002/tasks/TASK-001",
            r#"{"status":"done"}"#,
            true,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let mut events = Vec::new();
    while let Ok(ev) = rx.try_recv() {
        events.push(ev);
    }
    assert!(
        events
            .iter()
            .any(|ev| matches!(ev, LiveEvent::FeatureChanged { feature_id } if *feature_id == id)),
        "{events:?}"
    );
    let (_, v) = call(&e.app, get(&format!("/api/features/{id}"))).await;
    assert_eq!(req_state(&v["feature"], "FR-001")["state"], "claimed");
}

/// A damaged evidence file of a plain plan: the good records load and the
/// plan carries one `invalid_evidence` warning (spec §4.2).
#[tokio::test]
async fn plain_plan_detail_warns_about_a_damaged_evidence_file() {
    let e = env();
    call(
        &e.app,
        patch_json(
            &format!("/api/plans/{PLAN}/tasks/TASK-001"),
            r#"{"status":"done"}"#,
            true,
        ),
    )
    .await;
    let file = e
        .paths
        .plans
        .join("auth-gateway/evidence/PLAN-auth-gateway-001.jsonl");
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push_str("{\"type\":\"completion\",\"task\":\"TASK-0");
    std::fs::write(&file, text).unwrap();
    let (st, v) = call(&e.app, get(&format!("/api/plans/{PLAN}"))).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["evidence"].as_array().unwrap().len(), 1, "{v}");
    let codes: Vec<&str> = v["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|w| w["code"].as_str())
        .filter(|c| *c == "invalid_evidence")
        .collect();
    assert_eq!(codes.len(), 1, "{v}");
}

#[tokio::test]
async fn confirm_with_open_fix_is_400() {
    let e = env();
    let (id, _) = make_cov_feature(&e, true);
    let fix = e.paths.plans.join("shop/fix.md");
    std::fs::write(
        &fix,
        format!(
            "---\nid: PLAN-shop-021\nproject: shop\ntitle: Fix\nfixes: [{id}/FR-001]\n---\n## 04. Task Breakdown\n\n### TASK-001: Fix\n- status: todo\n"
        ),
    )
    .unwrap();
    plan_atlas::index::index_file(&e.state.store, &e.state.tax, &e.paths.plans, &fix).unwrap();
    let (st, v) = call(
        &e.app,
        patch_json(
            &format!("/api/features/{id}/requirements/FR-001"),
            r#"{"confirmed":true}"#,
            true,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{v}");
    assert!(v.to_string().contains("PLAN-shop-021"), "{v}");
    let (_, f) = call(&e.app, get(&format!("/api/features/{id}"))).await;
    let r = req_state(&f["feature"], "FR-001");
    assert_eq!(r["fix_plans"], serde_json::json!(["PLAN-shop-021"]));
    assert_eq!(f["feature"]["fix_plans"][0]["plan_id"], "PLAN-shop-021");
}

// --- resume and lineage fields (spec-lineage §7.2, §8) ---

#[tokio::test]
async fn resume_route_returns_open_work() {
    let e = env();
    let (id, _) = make_cov_feature(&e, true);
    let (st, v) = call(&e.app, get("/api/resume?project=shop")).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["project"], "shop");
    assert_eq!(v["open"][0]["id"], id.as_str());
    assert_eq!(v["selected"]["id"], id.as_str());
    assert_eq!(
        v["selected"]["truth_check"]["lost_commits"],
        serde_json::json!([])
    );
    let (st, v) = call(&e.app, get(&format!("/api/resume?project=shop&id={id}"))).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["selected"]["kind"], "feature");
}

#[tokio::test]
async fn resume_route_requires_project() {
    let e = env();
    let (st, v) = call(&e.app, get("/api/resume")).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{v}");
}

#[tokio::test]
async fn resume_route_unknown_id_is_404() {
    let e = env();
    let (st, v) = call(&e.app, get("/api/resume?project=shop&id=FEAT-shop-404")).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{v}");
}

#[tokio::test]
async fn plan_list_and_detail_carry_fixes() {
    let e = env();
    let (id, _) = make_cov_feature(&e, false);
    let fix = e.paths.plans.join("shop/fix.md");
    std::fs::write(
        &fix,
        format!(
            "---\nid: PLAN-shop-021\nproject: shop\ntitle: Fix\nfixes: [{id}/FR-001]\n---\n## 04. Task Breakdown\n\n### TASK-001: Fix\n- status: todo\n"
        ),
    )
    .unwrap();
    plan_atlas::index::index_file(&e.state.store, &e.state.tax, &e.paths.plans, &fix).unwrap();
    let fixes = serde_json::json!([format!("{id}/FR-001")]);
    let (_, list) = call(&e.app, get("/api/plans?project=shop")).await;
    let row = list
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "PLAN-shop-021")
        .unwrap();
    assert_eq!(row["fixes"], fixes);
    let (_, other) = call(&e.app, get("/api/plans?project=auth-gateway")).await;
    assert_eq!(other[0]["fixes"], serde_json::json!([]));
    let (st, d) = call(&e.app, get("/api/plans/PLAN-shop-021")).await;
    assert_eq!(st, StatusCode::OK, "{d}");
    assert_eq!(d["fixes"], fixes);
}

#[tokio::test]
async fn feature_list_carries_kind() {
    let e = env();
    let (id, _) = make_cov_feature(&e, false);
    plan_atlas::feature::ops::create_feature_op(
        &e.state.store,
        &e.state.tax,
        &e.paths,
        "shop",
        "Bump axum",
        None,
        "# Spec: Bump axum\n\n## Requirements\n- **FR-001**: Builds.\n\n## Out of scope\n- x\n",
        None,
        plan_atlas::feature::FeatureKind::Small,
        "2026-12-02",
    )
    .unwrap();
    let (st, v) = call(&e.app, get("/api/features?project=shop")).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let kinds: Vec<(&str, &str)> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["id"].as_str().unwrap(), f["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(
        kinds,
        [(id.as_str(), "feature"), ("FEAT-shop-002", "small")]
    );
    let (_, f) = call(&e.app, get("/api/features/FEAT-shop-002")).await;
    assert_eq!(f["feature"]["meta"]["kind"], "small");
    assert_eq!(f["feature"]["meta"]["changes"], serde_json::json!([]));
    assert_eq!(f["feature"]["fix_plans"], serde_json::json!([]));
}
