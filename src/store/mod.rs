//! SQLite index of plans. All methods are synchronous; async callers wrap
//! them in `spawn_blocking`.

mod events;
mod features;
mod plans;
mod search;

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use std::collections::BTreeMap;

use crate::feature::FeatureSummary;
use crate::plan::{Plan, RelationKind, Task, TaskStatus};
use crate::taxonomy::Taxonomy;

pub use events::{AgentView, EventKind, HookEvent, LiveTask, LogEntry, StepEvent, now_ms};
pub use search::fold;

const SCHEMA_V1: &str = include_str!("schema.sql");
/// v1 → v2: agent activity. Idempotent, so concurrent openers (server and
/// hook process) can both run it.
const MIGRATE_V2: &str = include_str!("schema_v2.sql");
/// v2 → v3: feature folders. Idempotent like v2; the `plans.feature` column
/// is added separately (see `add_feature_column`).
const MIGRATE_V3: &str = include_str!("schema_v3.sql");
/// v3 → v4: no table changes; clears every cached plan hash so the next
/// scan re-parses the files with the current parser (cached JSON written by an
/// older version lacks fields the parser now derives).
const MIGRATE_V4: &str = "UPDATE plans SET hash = '';";
/// v4 → v5: `events.ok` and `events.cmd_hash` (see `add_event_columns`) for
/// the new `post_tool` rows, plus `task_start` marker rows.
/// v5 → v6: `plans.fixes_feature` (see `add_fixes_column`), the feature a fix
/// plan points at. Every upgrade also runs `MIGRATE_V4`, so each plan is
/// re-read once and the column gets filled.
const SCHEMA_VERSION: i64 = 6;

/// `ALTER TABLE ... ADD COLUMN` fails if the column exists, so check first.
fn add_column(conn: &Connection, table: &str, name: &str, ty: &str) -> rusqlite::Result<()> {
    let has: bool = conn.query_row(
        &format!("SELECT count(*) FROM pragma_table_info('{table}') WHERE name = ?1"),
        [name],
        |r| r.get(0),
    )?;
    if !has {
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {name} {ty}"))?;
    }
    Ok(())
}

fn add_feature_column(conn: &Connection) -> rusqlite::Result<()> {
    add_column(conn, "plans", "feature", "TEXT")
}

/// v5: whether a Bash command succeeded and the hash of its normalised text.
fn add_event_columns(conn: &Connection) -> rusqlite::Result<()> {
    add_column(conn, "events", "ok", "INTEGER")?;
    add_column(conn, "events", "cmd_hash", "TEXT")
}

/// v6: the feature a fix plan's `fixes` target (spec-lineage §5.2), indexed.
fn add_fixes_column(conn: &Connection) -> rusqlite::Result<()> {
    add_column(conn, "plans", "fixes_feature", "TEXT")?;
    conn.execute_batch("CREATE INDEX IF NOT EXISTS plans_fixes_feature ON plans(fixes_feature)")
}

/// A write transaction that takes SQLite's write lock up front, so it waits
/// on `busy_timeout` instead of failing to upgrade a read lock mid-way.
pub(crate) fn immediate(conn: &Connection) -> rusqlite::Result<Transaction<'_>> {
    Transaction::new_unchecked(conn, TransactionBehavior::Immediate)
}

/// Switch to WAL. Switching a fresh database can report SQLITE_BUSY without
/// waiting on `busy_timeout` while another process (server vs hook) does the
/// same, so retry briefly.
fn enable_wal(conn: &Connection) -> rusqlite::Result<()> {
    let mut tries = 0;
    loop {
        // journal_mode returns a row; in-memory databases answer "memory".
        match conn.pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get::<_, String>(0)) {
            Ok(_) => return Ok(()),
            Err(rusqlite::Error::SqliteFailure(e, _))
                if e.code == rusqlite::ErrorCode::DatabaseBusy && tries < 100 =>
            {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(e) => return Err(e),
        }
    }
}

pub struct Store {
    conn: Mutex<Connection>,
    tax: Arc<Taxonomy>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct ProjectSummary {
    pub name: String,
    pub plan_count: u32,
    pub task_count: u32,
    pub done_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct PlanSummary {
    pub id: String,
    pub project: String,
    pub title: String,
    pub tags: Vec<String>,
    pub created: Option<String>,
    pub task_count: u32,
    pub done_count: u32,
    pub structured: bool,
    pub warnings_count: u32,
    /// Feature dir name (`NNN-slug`) when this is a feature's plan.md.
    pub feature: Option<String>,
    /// Requirements this plan fixes (`<feature id>/<requirement id>`).
    #[serde(default)]
    pub fixes: Vec<String>,
    /// The plan's tasks in file order, without bodies (cards, live activity).
    pub tasks: Vec<TaskBrief>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct TaskBrief {
    pub id: String,
    pub name: String,
    pub status: TaskStatus,
}

/// A declared relation pointing at a plan, from another plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct IncomingRelation {
    pub from_id: String,
    pub from_title: String,
    pub kind: RelationKind,
}

/// `GET /api/plans/{id}`: the plan plus what the plan page needs about its neighbours.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct PlanDetail {
    #[serde(flatten)]
    #[ts(flatten)]
    pub plan: Plan,
    pub incoming: Vec<IncomingRelation>,
    /// Title of each plan this plan's `related` entries point to (when indexed).
    pub outgoing_titles: BTreeMap<String, String>,
    /// Current completion and level of each done task (read from the plan's
    /// evidence file at request time).
    #[serde(default)]
    pub evidence: Vec<crate::evidence::TaskEvidence>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct TaskRow {
    pub plan_id: String,
    pub plan_title: String,
    pub project: String,
    /// Tags of the plan itself (board filters and groups by plan or task topics).
    pub plan_tags: Vec<String>,
    /// The task without its body (`body_md` is empty; bodies come from the plan).
    pub task: Task,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct TopicCount {
    pub tag: String,
    pub plans: u32,
    pub tasks: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub enum EdgeKind {
    Declared(RelationKind),
    SharedTopics(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub kind: EdgeKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Graph {
    pub nodes: Vec<PlanSummary>,
    pub edges: Vec<Edge>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct SearchResults {
    pub plans: Vec<PlanSummary>,
    pub tasks: Vec<TaskRow>,
    pub topics: Vec<TopicCount>,
    pub features: Vec<FeatureSummary>,
}

/// `tag` matches the plan's own tags or any of its tasks' tags.
/// `standalone` keeps only plans not belonging to a feature.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct PlanFilter {
    pub project: Option<String>,
    pub tag: Option<String>,
    #[serde(default)]
    pub standalone: bool,
}

/// `tag` matches the task's own tags.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct TaskFilter {
    pub project: Option<String>,
    pub tag: Option<String>,
}

impl Store {
    pub fn open(path: &Path, tax: Arc<Taxonomy>) -> Result<Store> {
        let conn = Connection::open(path)
            .with_context(|| format!("opening database {}", path.display()))?;
        Self::init(conn, tax)
    }

    fn init(conn: Connection, tax: Arc<Taxonomy>) -> Result<Store> {
        // First, so concurrent openers wait instead of failing with SQLITE_BUSY.
        conn.pragma_update(None, "busy_timeout", 2000)?;
        enable_wal(&conn).context("enabling WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?; // safe with WAL; avoids an fsync per commit
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version < SCHEMA_VERSION {
            // Server and hook process may both create the database: take the
            // write lock first, then re-read the version under it.
            let tx = immediate(&conn).context("locking for migration")?;
            let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
            if version < SCHEMA_VERSION {
                if version == 0 {
                    tx.execute_batch(SCHEMA_V1)?;
                }
                tx.execute_batch(MIGRATE_V2)?;
                add_feature_column(&tx)?;
                tx.execute_batch(MIGRATE_V3)?;
                tx.execute_batch(MIGRATE_V4)?;
                add_event_columns(&tx)?;
                add_fixes_column(&tx)?;
                tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            }
            tx.commit()?;
        } else if version > SCHEMA_VERSION {
            bail!("database schema version {version} is newer than supported ({SCHEMA_VERSION})");
        }
        Ok(Store {
            conn: Mutex::new(conn),
            tax,
        })
    }

    pub(crate) fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// SQLite `PRAGMA data_version`: changes whenever another connection
    /// (e.g. the hook process) commits to the database.
    pub fn data_version(&self) -> Result<i64> {
        Ok(self
            .conn()
            .pragma_query_value(None, "data_version", |r| r.get(0))?)
    }

    /// Total rows modified by this connection so far (for tests/diagnostics).
    pub fn total_changes(&self) -> u64 {
        self.conn().total_changes()
    }
}
