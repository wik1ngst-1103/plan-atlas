//! Operations shared by the REST API, the MCP server and the CLI.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::config::Paths;
use crate::evidence::Via;
use crate::evidence::ops::complete_task_op;
use crate::index::index_file;
use crate::plan::{Plan, TaskStatus, WriteError, set_task_status, write_atomic};
use crate::store::Store;
use crate::taxonomy::Taxonomy;

#[derive(Debug)]
pub enum OpError {
    /// Unknown or invalid plan/task id, or a plan file outside `paths.plans`.
    NotFound(String),
    /// Input that cannot be processed (e.g. unparseable frontmatter).
    Invalid(String),
    Internal(String),
}

impl OpError {
    pub fn internal(e: impl fmt::Display) -> Self {
        OpError::Internal(e.to_string())
    }
}

impl fmt::Display for OpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpError::NotFound(m) | OpError::Invalid(m) => write!(f, "{m}"),
            OpError::Internal(m) => write!(f, "internal error: {m}"),
        }
    }
}

impl std::error::Error for OpError {}

/// Ids are short `[A-Za-z0-9_-]` strings.
pub fn valid_id(id: &str) -> bool {
    (1..=100).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn plan_not_found(plan_id: &str) -> OpError {
    OpError::NotFound(format!("plan not found: {plan_id}"))
}

/// The plan's source file, only if it resolves to somewhere under `paths.plans`.
pub fn safe_plan_path(store: &Store, paths: &Paths, plan_id: &str) -> Result<PathBuf, OpError> {
    if !valid_id(plan_id) {
        return Err(plan_not_found(plan_id));
    }
    let raw = store
        .find_task_path(plan_id)
        .map_err(OpError::internal)?
        .ok_or_else(|| plan_not_found(plan_id))?;
    let root = std::fs::canonicalize(&paths.plans).map_err(OpError::internal)?;
    let canonical = std::fs::canonicalize(&raw).map_err(|_| plan_not_found(plan_id))?;
    if canonical.starts_with(&root) {
        // Contained: keep using the stored path. The canonical form differs on
        // macOS (`/private/var/…`) and Windows (`\\?\C:\…`) and must not leak
        // into the index or into paths shown to users.
        Ok(raw)
    } else {
        Err(plan_not_found(plan_id))
    }
}

const LOCK_FILE: &str = ".plan-atlas.lock";

/// Exclusive advisory lock on `<dir>/.plan-atlas.lock`, held until the
/// returned file is dropped. Serializes id assignment and plan writes across
/// threads and across processes (server, `plan-atlas mcp` per Claude
/// session, CLI).
pub fn lock_dir(dir: &Path) -> Result<std::fs::File, OpError> {
    let f = open_lock_file(dir)?;
    f.lock().map_err(OpError::internal)?;
    Ok(f)
}

/// [`lock_dir`] without waiting: `Ok(None)` when someone else holds it.
pub fn try_lock_dir(dir: &Path) -> Result<Option<std::fs::File>, OpError> {
    let f = open_lock_file(dir)?;
    match f.try_lock() {
        Ok(()) => Ok(Some(f)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(OpError::internal(e)),
    }
}

fn open_lock_file(dir: &Path) -> Result<std::fs::File, OpError> {
    std::fs::create_dir_all(dir).map_err(OpError::internal)?;
    std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(dir.join(LOCK_FILE))
        .map_err(OpError::internal)
}

/// Under the plan directory's lock: read → set the task's status line →
/// atomic write → reindex; returns the freshly indexed plan.
///
/// `Done` goes through [`complete_task_op`] without evidence, so every path
/// into `done` writes a completion record (spec §4.2). `InProgress` records a
/// start marker after the write (spec §7.2).
pub fn set_task_status_op(
    store: &Store,
    tax: &Taxonomy,
    paths: &Paths,
    plan_id: &str,
    task_id: &str,
    status: TaskStatus,
    via: Via,
) -> Result<Plan, OpError> {
    if status == TaskStatus::Done {
        return complete_task_op(store, tax, paths, plan_id, task_id, None, via, None)
            .map(|o| o.plan);
    }
    if !valid_id(task_id) {
        return Err(OpError::NotFound(format!("task not found: {task_id}")));
    }
    let path = safe_plan_path(store, paths, plan_id)?;
    let dir = path
        .parent()
        .ok_or_else(|| OpError::internal("plan path has no parent"))?;
    // Held across read → write → reindex so concurrent changes don't lose updates.
    let _lock = lock_dir(dir)?;
    let bytes = std::fs::read(&path).map_err(OpError::internal)?;
    let new = set_task_status(&bytes, task_id, status).map_err(|e| match e {
        WriteError::TaskNotFound(_) => {
            OpError::NotFound(format!("task not found: {task_id} in {plan_id}"))
        }
    })?;
    write_atomic(&path, &new).map_err(OpError::internal)?;
    let id = index_file(store, tax, &paths.plans, &path)
        .map_err(OpError::internal)?
        .unwrap_or_else(|| plan_id.to_string());
    if status == TaskStatus::InProgress {
        store
            .insert_task_start(plan_id, task_id, crate::store::now_ms())
            .map_err(OpError::internal)?;
    }
    store
        .get_plan(&id)
        .map_err(OpError::internal)?
        .ok_or_else(|| plan_not_found(&id))
}

/// Plan ids of `project`: the index plus the frontmatter of every visible
/// `*.md` in `dir` and every feature folder's `plan.md` (files the index may
/// not have picked up yet), plus every id that has an evidence file.
pub fn known_plan_ids(store: &Store, project: &str, dir: &Path) -> Result<Vec<String>, OpError> {
    let mut ids = store
        .plan_ids_for_project(project)
        .map_err(OpError::internal)?;
    let mut push = |path: &Path| {
        if let Ok(bytes) = std::fs::read(path) {
            ids.push(crate::plan::parse_plan(&bytes, path).id);
        }
    };
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(ids),
        Err(e) => return Err(OpError::internal(e)),
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "constitution.md" {
            continue;
        }
        if path.extension().is_some_and(|e| e == "md") && path.is_file() {
            push(&path);
        } else if crate::feature::layout::is_feature_dir_name(&name)
            && path.join("spec.md").is_file()
        {
            push(&path.join("plan.md"));
        }
    }
    ids.extend(crate::evidence::evidence_plan_ids(dir));
    Ok(ids)
}
