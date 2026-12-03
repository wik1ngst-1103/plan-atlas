//! Completing a task with evidence (spec §7.3). Shared by MCP, CLI, REST and
//! `set_task_status_op`, so every path into `done` writes a completion.

use std::path::Path;

use super::model::{CheckEvidence, CheckResult, CommitEvidence, Completion, TaskLevel, Via};
use super::store::{append_completion, completions_path, read_completions};
use super::verify::{cmd_hash, verify_commit};
use crate::config::Paths;
use crate::feature::{local_rfc3339, local_rfc3339_millis};
use crate::index::index_file;
use crate::ops::{OpError, lock_dir, safe_plan_path, valid_id};
use crate::plan::{Plan, TaskStatus, WriteError, parse_plan, set_task_status, write_atomic};
use crate::store::{Store, now_ms};
use crate::taxonomy::Taxonomy;

/// Limits of one completion (spec §4.2).
pub const MAX_CHECKS: usize = 10;
pub const MAX_COMMITS: usize = 20;
pub const MAX_COMMAND_CHARS: usize = 500;
pub const MAX_NOTE_CHARS: usize = 500;

#[derive(Debug, Default, Clone)]
pub struct EvidenceInput {
    pub commits: Vec<String>,
    pub checks: Vec<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CompleteOutcome {
    pub plan: Plan,
    pub level: TaskLevel,
    pub hints: Vec<String>,
}

fn validate(ev: &EvidenceInput) -> Result<(), OpError> {
    if ev.checks.len() > MAX_CHECKS {
        return Err(OpError::Invalid(format!(
            "too many checks: {} (at most {MAX_CHECKS})",
            ev.checks.len()
        )));
    }
    if ev.commits.len() > MAX_COMMITS {
        return Err(OpError::Invalid(format!(
            "too many commits: {} (at most {MAX_COMMITS})",
            ev.commits.len()
        )));
    }
    if let Some(c) = ev
        .checks
        .iter()
        .find(|c| c.chars().count() > MAX_COMMAND_CHARS)
    {
        return Err(OpError::Invalid(format!(
            "check command too long: {} characters (at most {MAX_COMMAND_CHARS})",
            c.chars().count()
        )));
    }
    if let Some(n) = &ev.note
        && n.chars().count() > MAX_NOTE_CHARS
    {
        return Err(OpError::Invalid(format!(
            "note too long: {} characters (at most {MAX_NOTE_CHARS})",
            n.chars().count()
        )));
    }
    Ok(())
}

fn task_not_found(task_id: &str, plan_id: &str) -> OpError {
    OpError::NotFound(format!("task not found: {task_id} in {plan_id}"))
}

/// Mark a task `done`, recording what was declared and what the binary could
/// check. Refused (nothing written, session links kept) only when the latest
/// observed run of a declared check failed. `cwd`: where to look for the git
/// repository (None = commits stay unverified).
#[allow(clippy::too_many_arguments)]
pub fn complete_task_op(
    store: &Store,
    tax: &Taxonomy,
    paths: &Paths,
    plan_id: &str,
    task_id: &str,
    evidence: Option<EvidenceInput>,
    via: Via,
    cwd: Option<&Path>,
) -> Result<CompleteOutcome, OpError> {
    if !valid_id(task_id) {
        return Err(OpError::NotFound(format!("task not found: {task_id}")));
    }
    if let Some(ev) = &evidence {
        validate(ev)?;
    }
    let path = safe_plan_path(store, paths, plan_id)?;
    let dir = path
        .parent()
        .ok_or_else(|| OpError::internal("plan path has no parent"))?;
    // Matching, the evidence append and the status write happen under one lock.
    let _lock = lock_dir(dir)?;
    let bytes = std::fs::read(&path).map_err(OpError::internal)?;
    let parsed = parse_plan(&bytes, &path);
    let task = parsed
        .tasks
        .iter()
        .find(|t| t.id == task_id)
        .ok_or_else(|| task_not_found(task_id, plan_id))?;
    if task.status == TaskStatus::Done {
        return already_done(store, &path, plan_id, task_id, evidence.is_some());
    }
    let new_bytes = set_task_status(&bytes, task_id, TaskStatus::Done).map_err(|e| match e {
        WriteError::TaskNotFound(_) => task_not_found(task_id, plan_id),
    })?;

    let mut completion = Completion {
        task: task_id.to_string(),
        at: local_rfc3339_millis(now_ms()),
        via,
        covers: task.covers.clone(),
        commits: vec![],
        checks: vec![],
        edits_observed: 0,
        note: None,
    };
    if let Some(ev) = evidence {
        for command in &ev.checks {
            let found = store
                .latest_check(plan_id, task_id, &cmd_hash(command))
                .map_err(OpError::internal)?;
            completion.checks.push(match found {
                Some((false, at)) => {
                    return Err(OpError::Invalid(format!(
                        "check failed: `{command}` last ran unsuccessfully at {}; fix it and \
                         run it again, or leave it out",
                        local_rfc3339(at)
                    )));
                }
                Some((true, at)) => CheckEvidence {
                    command: command.clone(),
                    result: CheckResult::Pass,
                    observed_at: Some(local_rfc3339(at)),
                },
                None => CheckEvidence {
                    command: command.clone(),
                    result: CheckResult::Unobserved,
                    observed_at: None,
                },
            });
        }
        completion.commits = ev
            .commits
            .iter()
            .map(|sha| match cwd {
                Some(cwd) => verify_commit(cwd, sha),
                None => CommitEvidence {
                    sha: sha.clone(),
                    verified: false,
                    repo: None,
                    files: vec![],
                },
            })
            .collect();
        completion.edits_observed = store
            .edits_observed(plan_id, task_id)
            .map_err(OpError::internal)?;
        completion.note = ev.note.filter(|n| !n.trim().is_empty());
    }
    let level = super::model::task_level(Some(&completion));

    append_completion(&completions_path(&path, plan_id), &completion).map_err(OpError::internal)?;
    write_atomic(&path, &new_bytes).map_err(OpError::internal)?;
    let id = index_file(store, tax, &paths.plans, &path)
        .map_err(OpError::internal)?
        .unwrap_or_else(|| plan_id.to_string());
    store
        .clear_task_sessions(plan_id, task_id)
        .map_err(OpError::internal)?;
    let plan = store
        .get_plan(&id)
        .map_err(OpError::internal)?
        .ok_or_else(|| OpError::NotFound(format!("plan not found: {id}")))?;

    let mut hints = Vec::new();
    if plan.feature.is_some() && level == TaskLevel::Claimed {
        hints.push(format!(
            "{task_id} is done but only claimed: no evidence the binary could check. \
             Requirements it covers stay unverified until a declared check is seen \
             passing or the user confirms them on the Coverage tab."
        ));
    }
    if completion
        .checks
        .iter()
        .any(|c| c.result == CheckResult::Unobserved)
        && !store.has_post_tool_events().map_err(OpError::internal)?
    {
        hints.push(
            "No command results have been recorded yet: run `plan-atlas setup` to install \
             the hooks that observe checks, then restart Claude Code."
                .to_string(),
        );
    }
    Ok(CompleteOutcome { plan, level, hints })
}

/// `complete_task` on a task that is already done: no transition, so no new
/// completion (spec §4.2); the task keeps its current evidence and level.
fn already_done(
    store: &Store,
    path: &Path,
    plan_id: &str,
    task_id: &str,
    with_evidence: bool,
) -> Result<CompleteOutcome, OpError> {
    let (completions, _) = read_completions(&completions_path(path, plan_id));
    let level = super::model::task_level(completions.get(task_id));
    let plan = store
        .get_plan(plan_id)
        .map_err(OpError::internal)?
        .ok_or_else(|| OpError::NotFound(format!("plan not found: {plan_id}")))?;
    let mut hints = Vec::new();
    if with_evidence {
        hints.push(format!(
            "{task_id} was already done, so this evidence was not recorded. To record new              evidence, call start_task, run the checks again, then complete_task with them."
        ));
    }
    Ok(CompleteOutcome { plan, level, hints })
}

/// Status changes made by rewriting a plan's Markdown (`update_plan`): tasks
/// that became `done` get an empty completion (via Plan; their session links
/// go after the write, see `unlink_done_tasks`); tasks that became
/// `in_progress` get a start marker. Tasks absent from `old` count as not done. The caller holds the plan dir's lock
/// and calls this before writing the new Markdown, so evidence is on disk
/// before the status line changes.
pub fn note_status_changes(
    store: &Store,
    plan_path: &Path,
    old: &Plan,
    new: &Plan,
) -> Result<(), OpError> {
    let old_status = |id: &str| old.tasks.iter().find(|t| t.id == id).map(|t| t.status);
    let file = completions_path(plan_path, &new.id);
    for task in &new.tasks {
        let before = old_status(&task.id);
        if task.status == TaskStatus::Done && before != Some(TaskStatus::Done) {
            let completion = Completion {
                task: task.id.clone(),
                at: local_rfc3339_millis(now_ms()),
                via: Via::Plan,
                covers: task.covers.clone(),
                commits: vec![],
                checks: vec![],
                edits_observed: 0,
                note: None,
            };
            append_completion(&file, &completion).map_err(OpError::internal)?;
        } else if task.status == TaskStatus::InProgress && before != Some(TaskStatus::InProgress) {
            store
                .insert_task_start(&new.id, &task.id, now_ms())
                .map_err(OpError::internal)?;
        }
    }
    Ok(())
}

/// Tasks that `new` marks done and `old` did not.
fn newly_done<'a>(old: &'a Plan, new: &'a Plan) -> impl Iterator<Item = &'a str> + 'a {
    new.tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Done)
        .filter(|t| {
            old.tasks.iter().find(|o| o.id == t.id).map(|o| o.status) != Some(TaskStatus::Done)
        })
        .map(|t| t.id.as_str())
}

/// After the plan file of `update_plan` was written: remove the session links
/// of the tasks it marked done (spec §7.2, "after the task is done").
pub fn unlink_done_tasks(store: &Store, old: &Plan, new: &Plan) -> Result<(), OpError> {
    for task_id in newly_done(old, new) {
        store
            .clear_task_sessions(&new.id, task_id)
            .map_err(OpError::internal)?;
    }
    Ok(())
}
