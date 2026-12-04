use std::path::{Path, PathBuf};
use std::sync::Arc;

use plan_atlas::feature::{Feature, FeatureStatus, FeatureSummary, Step, load_feature};
use plan_atlas::plan::{Plan, Relation, RelationKind, Section, Task, TaskStatus};
use plan_atlas::store::{IncomingRelation, PlanFilter, Store, TaskBrief, TaskFilter};
use plan_atlas::taxonomy::Taxonomy;
use rusqlite::Connection;
use tempfile::TempDir;

fn store() -> (TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open(
        &dir.path().join("i.db"),
        Arc::new(Taxonomy::embedded_default()),
    )
    .unwrap();
    (dir, s)
}

fn task(id: &str, name: &str, status: TaskStatus, tags: &[&str]) -> Task {
    Task {
        id: id.into(),
        name: name.into(),
        complexity: Some(2),
        model: None,
        effort: None,
        depends_on: vec![],
        status,
        tags: tags.iter().map(|s| s.to_string()).collect(),
        story: None,
        covers: vec![],
        converge: None,
        gap: None,
        body_md: format!("body of {name}"),
    }
}

fn plan(id: &str, project: &str, tags: &[&str], related: &[(&str, RelationKind)]) -> Plan {
    Plan {
        id: id.into(),
        project: project.into(),
        title: format!("Title {id}"),
        tags: tags.iter().map(|s| s.to_string()).collect(),
        related: related
            .iter()
            .map(|(to, kind)| Relation {
                to: to.to_string(),
                kind: *kind,
            })
            .collect(),
        created: Some("2026-11-01".into()),
        feature: None,
        fixes: vec![],
        sections: vec![Section {
            level: 2,
            title: "Overview".into(),
            anchor: "overview".into(),
            body_md: "overview text".into(),
            children: vec![],
        }],
        tasks: vec![
            task("T1", "First", TaskStatus::Done, &["tech/jwt"]),
            task("T2", "Second", TaskStatus::Todo, &[]),
        ],
        structured: true,
        source_path: PathBuf::from(format!("/plans/{id}.md")),
        content_hash: format!("hash-{id}"),
        warnings: vec![],
    }
}

#[test]
fn fts5_available() {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch(
        "CREATE VIRTUAL TABLE t USING fts5(a, tokenize='unicode61 remove_diacritics 2')",
    )
    .unwrap();
}

#[test]
fn store_is_send_sync() {
    fn check<T: Send + Sync>() {}
    check::<Store>();
}

#[test]
fn reopen_keeps_data() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("i.db");
    let tax = Arc::new(Taxonomy::embedded_default());
    Store::open(&db, tax.clone())
        .unwrap()
        .upsert_plan(&plan("a-001", "p", &[], &[]))
        .unwrap();
    let s = Store::open(&db, tax).unwrap();
    assert!(s.get_plan("a-001").unwrap().is_some());
}

#[test]
fn upsert_then_get_roundtrip() {
    let (_d, s) = store();
    let p = plan("auth-001", "demo", &["domain/security"], &[]);
    s.upsert_plan(&p).unwrap();
    assert_eq!(s.get_plan("auth-001").unwrap().unwrap(), p);
    assert!(s.get_plan("nope").unwrap().is_none());

    let plans = s.list_plans(&PlanFilter::default()).unwrap();
    assert_eq!(plans.len(), 1);
    assert_eq!((plans[0].task_count, plans[0].done_count), (2, 1));
    assert_eq!(plans[0].tags, vec!["domain/security"]);

    let projects = s.list_projects().unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(
        (
            projects[0].plan_count,
            projects[0].task_count,
            projects[0].done_count
        ),
        (1, 2, 1)
    );

    let by_tag = s
        .list_plans(&PlanFilter {
            project: None,
            tag: Some("tech/jwt".into()),
            standalone: false,
        })
        .unwrap();
    assert_eq!(by_tag.len(), 1); // via task tag
    let tasks = s
        .list_tasks(&TaskFilter {
            project: None,
            tag: Some("tech/jwt".into()),
        })
        .unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].task.id, "T1");
    assert_eq!(
        s.find_task_path("auth-001").unwrap().unwrap(),
        Path::new("/plans/auth-001.md")
    );
    assert_eq!(s.plan_ids_for_project("demo").unwrap(), vec!["auth-001"]);
}

#[test]
fn summaries_carry_task_briefs_in_order() {
    let (_d, s) = store();
    s.upsert_plan(&plan("auth-001", "demo", &[], &[])).unwrap();
    let plans = s.list_plans(&PlanFilter::default()).unwrap();
    assert_eq!(
        plans[0].tasks,
        vec![
            TaskBrief {
                id: "T1".into(),
                name: "First".into(),
                status: TaskStatus::Done,
            },
            TaskBrief {
                id: "T2".into(),
                name: "Second".into(),
                status: TaskStatus::Todo,
            },
        ]
    );
}

#[test]
fn plan_detail_has_both_relation_directions() {
    let (_d, s) = store();
    s.upsert_plan(&plan(
        "a-001",
        "demo",
        &[],
        &[("missing-001", RelationKind::RelatesTo)],
    ))
    .unwrap();
    s.upsert_plan(&plan(
        "b-001",
        "demo",
        &[],
        &[("a-001", RelationKind::DependsOn)],
    ))
    .unwrap();
    s.upsert_plan(&plan(
        "c-001",
        "demo",
        &[],
        &[("a-001", RelationKind::Extends)],
    ))
    .unwrap();

    let a = s.plan_detail("a-001").unwrap().unwrap();
    assert_eq!(a.plan.id, "a-001");
    assert_eq!(
        a.incoming,
        vec![
            IncomingRelation {
                from_id: "b-001".into(),
                from_title: "Title b-001".into(),
                kind: RelationKind::DependsOn,
            },
            IncomingRelation {
                from_id: "c-001".into(),
                from_title: "Title c-001".into(),
                kind: RelationKind::Extends,
            },
        ]
    );
    assert!(a.outgoing_titles.is_empty()); // target not indexed

    let b = s.plan_detail("b-001").unwrap().unwrap();
    assert!(b.incoming.is_empty());
    assert_eq!(b.outgoing_titles["a-001"], "Title a-001");
    assert!(s.plan_detail("nope").unwrap().is_none());
}

#[test]
fn upsert_same_hash_is_noop() {
    let (_d, s) = store();
    let mut p = plan("auth-001", "demo", &[], &[]);
    s.upsert_plan(&p).unwrap();
    let changes = s.total_changes();
    s.upsert_plan(&p).unwrap();
    assert_eq!(s.total_changes(), changes);

    p.content_hash = "other".into();
    p.title = "Changed".into();
    s.upsert_plan(&p).unwrap();
    assert!(s.total_changes() > changes);
    assert_eq!(s.get_plan("auth-001").unwrap().unwrap().title, "Changed");
    assert_eq!(s.list_tasks(&TaskFilter::default()).unwrap().len(), 2);
}

#[test]
fn delete_by_path_removes_tasks_and_tags() {
    let (_d, s) = store();
    let p = plan(
        "auth-001",
        "demo",
        &["domain/security"],
        &[("x", RelationKind::RelatesTo)],
    );
    s.upsert_plan(&p).unwrap();
    s.delete_by_path(&p.source_path).unwrap();
    assert!(s.get_plan("auth-001").unwrap().is_none());
    assert!(s.list_tasks(&TaskFilter::default()).unwrap().is_empty());
    assert!(s.topics().unwrap().is_empty());
    assert!(s.list_projects().unwrap().is_empty());
    let r = s.search("title", 10).unwrap();
    assert!(r.plans.is_empty() && r.tasks.is_empty());
    s.delete_by_path(&p.source_path).unwrap(); // idempotent
}

#[test]
fn graph_has_declared_and_shared_edges() {
    let (_d, s) = store();
    s.upsert_plan(&plan(
        "auth-001",
        "demo",
        &["domain/security", "tech/jwt", "type/feature"],
        &[],
    ))
    .unwrap();
    s.upsert_plan(&plan(
        "auth-002",
        "demo",
        &["domain/security", "tech/jwt"],
        &[("auth-001", RelationKind::DependsOn)],
    ))
    .unwrap();
    s.upsert_plan(&plan(
        "rag-002",
        "demo",
        &["tech/jwt", "type/feature"],
        &[("ghost-9", RelationKind::RelatesTo)],
    ))
    .unwrap();
    let g = s.graph().unwrap();
    assert_eq!(g.nodes.len(), 3);
    let v = serde_json::to_value(&g.edges).unwrap();
    assert_eq!(
        v,
        serde_json::json!([
            {"from": "auth-002", "to": "auth-001", "kind": {"type": "declared", "value": "depends_on"}},
            {"from": "auth-001", "to": "rag-002", "kind": {"type": "shared_topics", "value": ["tech/jwt"]}},
            {"from": "auth-002", "to": "rag-002", "kind": {"type": "shared_topics", "value": ["tech/jwt"]}},
        ])
    );
}

#[test]
fn search_without_diacritics() {
    let (_d, s) = store();
    let mut p = plan("auth-001", "demo", &["domain/security"], &[]);
    p.sections[0].body_md = "Tính năng đăng nhập bằng email".into();
    p.tasks[1].body_md = "Viết màn hình Đăng Nhập".into();
    p.tasks[0].tags.clear(); // tech/jwt's label also contains "đăng nhập"
    s.upsert_plan(&p).unwrap();
    let mut other = plan("other-001", "demo", &["domain/data"], &[]);
    other.tasks[0].tags.clear();
    s.upsert_plan(&other).unwrap();

    let r = s.search("dang nhap", 10).unwrap();
    assert_eq!(r.plans.len(), 1);
    assert_eq!(r.plans[0].id, "auth-001");
    assert_eq!(r.tasks.len(), 1);
    assert_eq!(r.tasks[0].task.id, "T2");
    assert_eq!(s.search("ĐĂNG nh", 10).unwrap().plans.len(), 1); // prefix + case

    // taxonomy label "Bảo mật" is indexed, and topics match it too
    let r = s.search("bao mat", 10).unwrap();
    assert_eq!(r.plans.len(), 1);
    assert_eq!(r.plans[0].id, "auth-001");
    assert!(r.topics.iter().any(|t| t.tag == "domain/security"));
    assert!(s.search("security", 10).unwrap().plans.len() == 1);

    assert!(s.search("   ", 10).unwrap().plans.is_empty());
    assert!(s.search("\"", 10).unwrap().plans.is_empty());
    assert_eq!(s.search("title", 1).unwrap().plans.len(), 1); // limit
}

#[test]
fn data_version_changes_on_other_connection_commit() {
    let (d, s) = store();
    let before = s.data_version().unwrap();
    let other = Connection::open(d.path().join("i.db")).unwrap();
    other
        .execute(
            "INSERT INTO plans (id, project, title, path, json, hash, created, structured, warnings_count)
             VALUES ('x', 'p', 't', '/x.md', '{}', 'h', NULL, 0, 0)",
            [],
        )
        .unwrap();
    assert_ne!(s.data_version().unwrap(), before);
}

#[test]
fn bulk_upsert_1000_plans_is_fast() {
    let (_d, s) = store();
    let start = std::time::Instant::now();
    for i in 0..1000 {
        let mut p = plan(&format!("bulk-{i:04}"), "bulk", &["domain/data"], &[]);
        p.tasks.push(task("T3", "Third", TaskStatus::Todo, &[]));
        p.sections[0].body_md = format!("tính năng số {i} đăng nhập");
        s.upsert_plan(&p).unwrap();
    }
    let elapsed = start.elapsed();
    println!("bulk upsert of 1000 plans: {elapsed:?}");
    // Regression guard for the O(n²) FTS delete, not a benchmark: Windows CI
    // runners have much slower fsync, so they get a looser bound.
    let limit = if cfg!(windows) { 20 } else { 5 };
    assert!(elapsed.as_secs() < limit, "too slow: {elapsed:?}");
    let r = s.search("dang nhap", 5).unwrap();
    assert_eq!(r.plans.len(), 5);
    assert_eq!(s.search("title bulk-0042", 10).unwrap().plans.len(), 1);
    assert_eq!(s.list_plans(&PlanFilter::default()).unwrap().len(), 1000);
    // re-upserting a changed plan replaces its FTS rows instead of duplicating them
    let mut p = plan("bulk-0042", "bulk", &[], &[]);
    p.content_hash = "changed".into();
    s.upsert_plan(&p).unwrap();
    assert_eq!(s.search("title bulk-0042", 10).unwrap().plans.len(), 1);
}

#[test]
fn migrates_v1_database_to_v2() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("old.db");
    {
        let c = Connection::open(&db).unwrap();
        c.execute_batch(include_str!("../src/store/schema.sql"))
            .unwrap();
        c.pragma_update(None, "user_version", 1).unwrap();
        c.execute(
            "INSERT INTO plans VALUES ('PLAN-a-001','a','A','/x.md','{}','h',NULL,1,0)",
            [],
        )
        .unwrap();
    }
    let tax = Arc::new(Taxonomy::embedded_default());
    let s = Store::open(&db, tax.clone()).unwrap();
    s.set_session_task("s", "PLAN-a-001", "TASK-001").unwrap();
    assert!(s.live_agents().unwrap().is_empty());
    drop(s);
    // Re-opening an up-to-date database is a no-op.
    Store::open(&db, tax).unwrap();
    let c = Connection::open(&db).unwrap();
    let v: i64 = c
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, 6);
    let plans: i64 = c
        .query_row("SELECT COUNT(*) FROM plans", [], |r| r.get(0))
        .unwrap();
    assert_eq!(plans, 1, "existing rows survive the migration");
}

#[test]
fn task_rows_carry_no_body_but_plan_tags() {
    let (_d, s) = store();
    s.upsert_plan(&plan(
        "auth-001",
        "demo",
        &["domain/security", "type/feature"],
        &[],
    ))
    .unwrap();
    let rows = s.list_tasks(&TaskFilter::default()).unwrap();
    assert_eq!(rows.len(), 2);
    for r in &rows {
        assert_eq!(r.task.body_md, "");
        assert_eq!(r.plan_tags, vec!["domain/security", "type/feature"]);
    }
    let t1 = &rows[0].task;
    assert_eq!(
        (t1.id.as_str(), t1.name.as_str(), t1.complexity, t1.status),
        ("T1", "First", Some(2), TaskStatus::Done)
    );
    assert_eq!(t1.tags, vec!["tech/jwt"]);
    // The full plan still has the bodies.
    assert_eq!(
        s.get_plan("auth-001").unwrap().unwrap().tasks[0].body_md,
        "body of First"
    );
}

#[test]
fn tasks_inherit_plan_topics() {
    let (_d, s) = store();
    // Plan tags domain/security (plan only) and tech/jwt (also on task T1).
    s.upsert_plan(&plan(
        "auth-001",
        "demo",
        &["domain/security", "tech/jwt"],
        &[],
    ))
    .unwrap();
    s.upsert_plan(&plan("other-001", "demo", &[], &[])).unwrap();
    let by = |tag: &str| {
        s.list_tasks(&TaskFilter {
            project: None,
            tag: Some(tag.into()),
        })
        .unwrap()
        .iter()
        .map(|r| format!("{}/{}", r.plan_id, r.task.id))
        .collect::<Vec<_>>()
    };
    assert_eq!(by("domain/security"), ["auth-001/T1", "auth-001/T2"]);
    // tech/jwt: both tasks of auth-001 via the plan, plus other-001/T1 directly; each once.
    assert_eq!(
        by("tech/jwt"),
        ["auth-001/T1", "auth-001/T2", "other-001/T1"]
    );

    let topics = s.topics().unwrap();
    let count = |tag: &str| {
        let t = topics.iter().find(|t| t.tag == tag).unwrap();
        (t.plans, t.tasks)
    };
    assert_eq!(count("domain/security"), (1, 2));
    assert_eq!(count("tech/jwt"), (2, 3));
}

#[test]
fn concurrent_first_open_creates_schema_once() {
    for _ in 0..5 {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("atlas.db");
        let barrier = Arc::new(std::sync::Barrier::new(8));
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let (db, barrier) = (db.clone(), barrier.clone());
                std::thread::spawn(move || {
                    barrier.wait();
                    Store::open(&db, Arc::new(Taxonomy::embedded_default())).map(|_| ())
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap().expect("every opener succeeds");
        }
        let conn = Connection::open(&db).unwrap();
        let v: i64 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, 6);
    }
}

#[test]
fn schema_v1_script_is_idempotent() {
    let sql = include_str!("../src/store/schema.sql");
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(sql).unwrap();
    conn.execute_batch(sql)
        .expect("re-running the schema is harmless");
}

const FEATURE_SPEC: &str = "---
id: FEAT-shop-003
project: shop
feature: 003-product-reviews
title: Đánh giá sản phẩm
status: active
track:
  proposed: [checklist]
  confirmed: true
  confirmed_at: 2026-12-02
---
# Feature Specification: Đánh giá sản phẩm

## Requirements
- **FR-001**: Shoppers can post a review to the moderation queue.
";

const FEATURE_PLAN: &str = "---
id: PLAN-shop-003
project: shop
title: Product reviews plan
feature: 003-product-reviews
---
## 04. Task Breakdown

### TASK-001: Review model
- status: done

### TASK-002: Review API
- status: in_progress
";

fn write_file(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A feature dir under `root` loaded from disk, plus its plan.
fn feature_fixture(root: &Path) -> (Feature, Plan) {
    let dir = root.join("shop").join("003-product-reviews");
    write_file(&dir.join("spec.md"), FEATURE_SPEC);
    write_file(&dir.join("plan.md"), FEATURE_PLAN);
    write_file(
        &dir.join("checklists/security.md"),
        "# Security\n- [ ] CHK001 Rate limited plugh\n",
    );
    write_file(
        &dir.join("docs/notes.md"),
        "# Notes\n\n## Spam\n\nHeuristics xyzzy\n",
    );
    let (f, plan) = load_feature(&Taxonomy::embedded_default(), &dir).unwrap();
    (f, plan.unwrap())
}

fn feature_fts_rows(db: &Path) -> i64 {
    Connection::open(db)
        .unwrap()
        .query_row(
            "SELECT count(*) FROM search_fts WHERE kind IN ('feature', 'doc')",
            [],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn migrates_v2_to_current() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("i.db");
    let p = plan("a-001", "demo", &[], &[]);
    {
        let conn = Connection::open(&db).unwrap();
        conn.execute_batch(include_str!("../src/store/schema.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../src/store/schema_v2.sql"))
            .unwrap();
        conn.execute(
            "INSERT INTO plans (id, project, title, path, json, hash, created, structured, warnings_count)
             VALUES (?1, 'demo', ?2, '/plans/a-001.md', ?3, 'hash-a-001', NULL, 1, 0)",
            rusqlite::params![p.id, p.title, serde_json::to_string(&p).unwrap()],
        )
        .unwrap();
        conn.pragma_update(None, "user_version", 2).unwrap();
    }
    let tax = Arc::new(Taxonomy::embedded_default());
    let s = Store::open(&db, tax.clone()).unwrap();
    let v: i64 = Connection::open(&db)
        .unwrap()
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, 6);
    assert_eq!(s.get_plan("a-001").unwrap().unwrap(), p);
    let plans = s.list_plans(&PlanFilter::default()).unwrap();
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].feature, None);
    assert!(s.list_features(None).unwrap().is_empty());
    drop(s);
    // reopening an up-to-date database is a no-op
    let s = Store::open(&db, tax).unwrap();
    assert!(s.get_plan("a-001").unwrap().is_some());
}

#[test]
fn feature_roundtrip() {
    let (d, s) = store();
    let (f, p) = feature_fixture(d.path());
    s.upsert_plan(&p).unwrap();
    s.upsert_feature(&f).unwrap();
    s.upsert_feature(&f).unwrap(); // re-upsert replaces, never duplicates
    assert_eq!(s.get_feature("FEAT-shop-003").unwrap().unwrap(), f);
    assert!(s.get_feature("nope").unwrap().is_none());
    assert_eq!(s.feature_dir("FEAT-shop-003").unwrap(), Some(f.dir.clone()));
    assert_eq!(s.all_feature_dirs().unwrap(), vec![f.dir.clone()]);

    let list = s.list_features(Some("shop")).unwrap();
    assert_eq!(
        list,
        vec![FeatureSummary {
            id: "FEAT-shop-003".into(),
            project: "shop".into(),
            feature: "003-product-reviews".into(),
            title: "Đánh giá sản phẩm".into(),
            kind: Default::default(),
            status: FeatureStatus::Active,
            current: Some(Step::Implement),
            task_count: 2,
            done_count: 1,
            checklist_pending: true,
            proposal_pending: false,
            coverage: plan_atlas::feature::coverage::CoverageCounts {
                uncovered: 1,
                ..Default::default()
            },
        }]
    );
    assert_eq!(s.list_features(None).unwrap().len(), 1);
    assert!(s.list_features(Some("other")).unwrap().is_empty());
    // 1 feature row + 1 checklist + 1 doc
    assert_eq!(feature_fts_rows(&d.path().join("i.db")), 3);

    assert_eq!(
        s.delete_feature_by_dir(&f.dir).unwrap().as_deref(),
        Some("FEAT-shop-003")
    );
    assert!(s.get_feature("FEAT-shop-003").unwrap().is_none());
    assert_eq!(feature_fts_rows(&d.path().join("i.db")), 0);
    assert!(s.search("xyzzy", 10).unwrap().features.is_empty());
    assert_eq!(s.delete_feature_by_dir(&f.dir).unwrap(), None);
}

#[test]
fn standalone_filter_hides_feature_plans() {
    let (_d, s) = store();
    let mut fp = plan("PLAN-shop-003", "shop", &[], &[]);
    fp.feature = Some("003-product-reviews".into());
    s.upsert_plan(&fp).unwrap();
    s.upsert_plan(&plan("PLAN-shop-001", "shop", &[], &[]))
        .unwrap();

    let all = s.list_plans(&PlanFilter::default()).unwrap();
    assert_eq!(all.len(), 2);
    let linked = all.iter().find(|p| p.id == "PLAN-shop-003").unwrap();
    assert_eq!(linked.feature.as_deref(), Some("003-product-reviews"));

    let standalone = s
        .list_plans(&PlanFilter {
            standalone: true,
            ..Default::default()
        })
        .unwrap();
    let ids: Vec<_> = standalone.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, vec!["PLAN-shop-001"]);
}

#[test]
fn search_finds_spec_and_doc_text() {
    let (d, s) = store();
    let (f, p) = feature_fixture(d.path());
    s.upsert_plan(&p).unwrap();
    s.upsert_feature(&f).unwrap();

    let r = s.search("danh gia", 10).unwrap();
    assert_eq!(r.features.len(), 1);
    assert_eq!(r.features[0].id, "FEAT-shop-003");
    // spec body, doc body and checklist items are all searchable
    assert_eq!(s.search("moderation", 10).unwrap().features.len(), 1);
    assert_eq!(s.search("xyzzy", 10).unwrap().features.len(), 1);
    assert_eq!(s.search("plugh", 10).unwrap().features.len(), 1);
    assert!(s.search("nothingmatches", 10).unwrap().features.is_empty());
}

#[test]
fn upsert_updates_feature_membership_with_same_hash() {
    let (_d, s) = store();
    let mut p = plan("PLAN-shop-003", "shop", &[], &[]);
    s.upsert_plan(&p).unwrap();
    p.feature = Some("003-product-reviews".into());
    s.upsert_plan(&p).unwrap();
    let got = s.get_plan("PLAN-shop-003").unwrap().unwrap();
    assert_eq!(got.feature.as_deref(), Some("003-product-reviews"));
    let listed = s.list_plans(&PlanFilter::default()).unwrap();
    assert_eq!(listed[0].feature.as_deref(), Some("003-product-reviews"));

    p.feature = None;
    s.upsert_plan(&p).unwrap();
    let listed = s.list_plans(&PlanFilter::default()).unwrap();
    assert_eq!(listed[0].feature, None);
}

/// Plan JSON as v0.2.0 cached it: no task `story`/`covers`/`converge`/`gap`,
/// no plan `feature`.
fn v0_2_plan_json(p: &Plan) -> String {
    let mut v = serde_json::to_value(p).unwrap();
    v.as_object_mut().unwrap().remove("feature");
    for t in v["tasks"].as_array_mut().unwrap() {
        let t = t.as_object_mut().unwrap();
        for k in ["story", "covers", "converge", "gap"] {
            t.remove(k);
        }
    }
    v.to_string()
}

#[test]
fn reads_plans_cached_by_older_versions() {
    for from in [2, 3] {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("i.db");
        let p = plan("a-001", "demo", &[], &[]);
        {
            let conn = Connection::open(&db).unwrap();
            conn.execute_batch(include_str!("../src/store/schema.sql"))
                .unwrap();
            conn.execute_batch(include_str!("../src/store/schema_v2.sql"))
                .unwrap();
            if from == 3 {
                conn.execute_batch("ALTER TABLE plans ADD COLUMN feature TEXT")
                    .unwrap();
                conn.execute_batch(include_str!("../src/store/schema_v3.sql"))
                    .unwrap();
            }
            let json = v0_2_plan_json(&p);
            conn.execute(
                "INSERT INTO plans (id, project, title, path, json, hash, created, structured, warnings_count)
                 VALUES (?1, 'demo', ?2, '/plans/a-001.md', ?3, 'hash-a-001', NULL, 1, 0)",
                rusqlite::params![p.id, p.title, json],
            )
            .unwrap();
            for (pos, t) in p.tasks.iter().enumerate() {
                let mut tj = serde_json::to_value(t).unwrap();
                for k in ["story", "covers", "converge", "gap"] {
                    tj.as_object_mut().unwrap().remove(k);
                }
                conn.execute(
                    "INSERT INTO tasks (plan_id, id, pos, name, status, complexity, json)
                     VALUES (?1, ?2, ?3, ?4, 'todo', 2, ?5)",
                    rusqlite::params![p.id, t.id, pos as i64, t.name, tj.to_string()],
                )
                .unwrap();
            }
            conn.pragma_update(None, "user_version", from).unwrap();
        }
        let s = Store::open(&db, Arc::new(Taxonomy::embedded_default())).unwrap();
        assert_eq!(s.get_plan("a-001").unwrap().unwrap(), p, "from v{from}");
        assert_eq!(s.list_tasks(&TaskFilter::default()).unwrap().len(), 2);
        // The cached hash is cleared so the next scan re-parses every file.
        let hash: String = Connection::open(&db)
            .unwrap()
            .query_row("SELECT hash FROM plans", [], |r| r.get(0))
            .unwrap();
        assert_eq!(hash, "", "from v{from}");
    }
}

// --- evidence: post-tool events and task start marks (schema v5) ---

fn hook_ev(
    session: &str,
    kind: plan_atlas::store::EventKind,
    tool: Option<&str>,
    at: i64,
) -> plan_atlas::store::HookEvent {
    let step = (kind == plan_atlas::store::EventKind::PreTool)
        .then(|| plan_atlas::events::humanize(tool.unwrap_or("Read"), &serde_json::json!({})));
    plan_atlas::store::HookEvent {
        at,
        session_id: session.into(),
        agent_id: "main".into(),
        role: "main".into(),
        kind,
        tool: tool.map(str::to_string),
        step,
        ok: None,
        cmd_hash: None,
    }
}

fn post_tool(session: &str, hash: &str, ok: bool, at: i64) -> plan_atlas::store::HookEvent {
    let mut ev = hook_ev(session, plan_atlas::store::EventKind::PostTool, None, at);
    ev.ok = Some(ok);
    ev.cmd_hash = Some(hash.into());
    ev
}

fn event_columns(db: &Path) -> Vec<String> {
    let c = Connection::open(db).unwrap();
    let mut stmt = c
        .prepare("SELECT name FROM pragma_table_info('events')")
        .unwrap();
    stmt.query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn v4_database_migrates_to_v5() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("i.db");
    let tax = Arc::new(Taxonomy::embedded_default());
    drop(Store::open(&db, tax.clone()).unwrap());
    {
        let c = Connection::open(&db).unwrap();
        c.execute_batch(
            "ALTER TABLE events DROP COLUMN ok; ALTER TABLE events DROP COLUMN cmd_hash;",
        )
        .unwrap();
        c.pragma_update(None, "user_version", 4).unwrap();
    }
    assert!(!event_columns(&db).contains(&"ok".to_string()));
    drop(Store::open(&db, tax.clone()).unwrap());
    let cols = event_columns(&db);
    assert!(cols.contains(&"ok".to_string()), "{cols:?}");
    assert!(cols.contains(&"cmd_hash".to_string()), "{cols:?}");
    let v: i64 = Connection::open(&db)
        .unwrap()
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, 6);
    // Reopening an up-to-date database is a no-op.
    Store::open(&db, tax).unwrap();
}

#[test]
fn post_tool_is_stored_only_when_linked() {
    let (_d, s) = store();
    assert!(!s.insert_post_tool(&post_tool("s1", "h", true, 10)).unwrap());
    assert_eq!(s.max_event_id().unwrap(), 0);
    s.set_session_task("s1", "PLAN-a-001", "TASK-001").unwrap();
    assert!(s.insert_post_tool(&post_tool("s1", "h", true, 20)).unwrap());
    assert_eq!(
        s.latest_check("PLAN-a-001", "TASK-001", "h").unwrap(),
        Some((true, 20))
    );
}

#[test]
fn latest_check_takes_newest_after_marker() {
    let (_d, s) = store();
    s.set_session_task("s1", "P", "T").unwrap();
    s.insert_task_start("P", "T", 10).unwrap();
    s.insert_post_tool(&post_tool("s1", "h", false, 20))
        .unwrap();
    s.insert_post_tool(&post_tool("s1", "h", true, 30)).unwrap();
    assert_eq!(s.latest_check("P", "T", "h").unwrap(), Some((true, 30)));
    s.insert_task_start("P", "T", 40).unwrap();
    assert_eq!(s.latest_check("P", "T", "h").unwrap(), None);
    s.insert_post_tool(&post_tool("s1", "h", false, 50))
        .unwrap();
    assert_eq!(s.latest_check("P", "T", "h").unwrap(), Some((false, 50)));
    assert_eq!(s.latest_check("P", "T", "other").unwrap(), None);
    assert_eq!(s.latest_check("P", "T2", "h").unwrap(), None);
}

#[test]
fn latest_check_without_marker_uses_all_rows() {
    let (_d, s) = store();
    s.set_session_task("s1", "P", "T").unwrap();
    s.insert_post_tool(&post_tool("s1", "h", true, 20)).unwrap();
    s.insert_post_tool(&post_tool("s1", "h", false, 30))
        .unwrap();
    assert_eq!(s.latest_check("P", "T", "h").unwrap(), Some((false, 30)));
}

#[test]
fn edits_observed_counts_edit_tools_after_marker() {
    use plan_atlas::store::EventKind::PreTool;
    let (_d, s) = store();
    s.set_session_task("s1", "P", "T").unwrap();
    s.insert_event(&hook_ev("s1", PreTool, Some("Edit"), 5))
        .unwrap();
    s.insert_task_start("P", "T", 10).unwrap();
    for tool in ["Edit", "Write", "Bash", "NotebookEdit"] {
        s.insert_event(&hook_ev("s1", PreTool, Some(tool), 20))
            .unwrap();
    }
    assert_eq!(s.edits_observed("P", "T").unwrap(), 3);
    assert_eq!(s.edits_observed("P", "other").unwrap(), 0);
}

#[test]
fn clear_task_sessions_removes_only_that_task() {
    let (_d, s) = store();
    s.set_session_task("s1", "P", "T1").unwrap();
    s.set_session_task("s2", "P", "T1").unwrap();
    s.set_session_task("s3", "P", "T2").unwrap();
    s.clear_task_sessions("P", "T1").unwrap();
    assert!(!s.insert_post_tool(&post_tool("s1", "h", true, 1)).unwrap());
    assert!(!s.insert_post_tool(&post_tool("s2", "h", true, 1)).unwrap());
    assert!(s.insert_post_tool(&post_tool("s3", "h", true, 1)).unwrap());
}

#[test]
fn new_kinds_do_not_appear_in_live_or_log() {
    use plan_atlas::store::EventKind::PreTool;
    let (_d, s) = store();
    s.set_session_task("s1", "P", "T").unwrap();
    let at = plan_atlas::store::now_ms();
    s.insert_event(&hook_ev("s1", PreTool, Some("Read"), at))
        .unwrap();
    let live = s.live_agents().unwrap();
    let log = s.task_log("P", "T", 50).unwrap();
    let steps = s.steps_after(0).unwrap();
    s.insert_task_start("P", "T", at + 1).unwrap();
    s.insert_post_tool(&post_tool("s1", "h", true, at + 2))
        .unwrap();
    assert_eq!(s.live_agents().unwrap(), live);
    assert_eq!(s.task_log("P", "T", 50).unwrap(), log);
    assert_eq!(s.steps_after(0).unwrap(), steps);
    assert!(s.has_post_tool_events().unwrap());
}

#[test]
fn has_post_tool_events_reports_any_row() {
    let (_d, s) = store();
    assert!(!s.has_post_tool_events().unwrap());
    s.insert_task_start("P", "T", 1).unwrap();
    assert!(!s.has_post_tool_events().unwrap());
    s.set_session_task("s1", "P", "T").unwrap();
    s.insert_post_tool(&post_tool("s1", "h", true, 2)).unwrap();
    assert!(s.has_post_tool_events().unwrap());
}

// --- lineage: fix plans (schema v6) ---

fn plan_columns(db: &Path) -> Vec<String> {
    let c = Connection::open(db).unwrap();
    let mut stmt = c
        .prepare("SELECT name FROM pragma_table_info('plans')")
        .unwrap();
    stmt.query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn v5_database_migrates_to_v6() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("i.db");
    let tax = Arc::new(Taxonomy::embedded_default());
    {
        let s = Store::open(&db, tax.clone()).unwrap();
        s.upsert_plan(&plan("P1", "shop", &[], &[])).unwrap();
    }
    {
        let c = Connection::open(&db).unwrap();
        c.execute_batch("DROP INDEX IF EXISTS plans_fixes_feature; ALTER TABLE plans DROP COLUMN fixes_feature;")
            .unwrap();
        c.pragma_update(None, "user_version", 5).unwrap();
    }
    assert!(!plan_columns(&db).contains(&"fixes_feature".to_string()));
    drop(Store::open(&db, tax.clone()).unwrap());
    assert!(plan_columns(&db).contains(&"fixes_feature".to_string()));
    let c = Connection::open(&db).unwrap();
    let v: i64 = c
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, 6);
    // Every plan is re-read once after the upgrade.
    let hash: String = c
        .query_row("SELECT hash FROM plans WHERE id = 'P1'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(hash, "");
    Store::open(&db, tax).unwrap();
}

#[test]
fn fix_plans_for_returns_only_plans_targeting_the_feature() {
    let (_d, s) = store();
    let mut a = plan("PLAN-shop-021", "shop", &[], &[]);
    a.fixes = vec!["FEAT-shop-003/FR-002".into()];
    let mut b = plan("PLAN-shop-009", "shop", &[], &[]);
    b.fixes = vec!["FEAT-shop-003/FR-001".into(), "FEAT-shop-003/SC-001".into()];
    let mut other = plan("PLAN-shop-010", "shop", &[], &[]);
    other.fixes = vec!["FEAT-shop-004/FR-001".into()];
    let mut mixed = plan("PLAN-shop-011", "shop", &[], &[]);
    mixed.fixes = vec!["FEAT-shop-003/FR-001".into(), "FEAT-shop-004/FR-001".into()];
    let plain = plan("PLAN-shop-001", "shop", &[], &[]);
    for p in [&a, &b, &other, &mixed, &plain] {
        s.upsert_plan(p).unwrap();
    }
    let ids: Vec<String> = s
        .fix_plans_for("FEAT-shop-003")
        .unwrap()
        .into_iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(ids, ["PLAN-shop-009", "PLAN-shop-021"]);
    assert_eq!(s.fix_plans_for("FEAT-shop-004").unwrap().len(), 1);

    // Changing the target moves the plan.
    a.fixes = vec!["FEAT-shop-004/FR-001".into()];
    a.content_hash = "changed".into();
    s.upsert_plan(&a).unwrap();
    assert_eq!(s.fix_plans_for("FEAT-shop-003").unwrap().len(), 1);
    assert_eq!(s.fix_plans_for("FEAT-shop-004").unwrap().len(), 2);
}
