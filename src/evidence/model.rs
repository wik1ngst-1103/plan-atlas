//! Evidence records (spec §4.2) and a done task's evidence level (spec §5.1).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub enum CheckResult {
    Pass,
    Unobserved,
}

/// The path a task took into `done`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub enum Via {
    Mcp,
    Cli,
    Web,
    /// The status changed to `done` inside an `update_plan` write.
    Plan,
}

/// Ordered from weakest to strongest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub enum TaskLevel {
    Claimed,
    Implemented,
    Verified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct CommitEvidence {
    /// Full 40-char sha when verified, otherwise as declared.
    pub sha: String,
    /// The binary found the commit in the repository.
    pub verified: bool,
    #[serde(default)]
    pub repo: Option<String>,
    /// Changed files (at most 200); only when verified.
    #[serde(default)]
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct CheckEvidence {
    /// Verbatim as declared by the agent.
    pub command: String,
    pub result: CheckResult,
    #[serde(default)]
    pub observed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Completion {
    pub task: String,
    /// RFC 3339 with the local offset.
    pub at: String,
    pub via: Via,
    /// Snapshot of the task's `covers` when it was completed.
    #[serde(default)]
    pub covers: Vec<String>,
    #[serde(default)]
    pub commits: Vec<CommitEvidence>,
    #[serde(default)]
    pub checks: Vec<CheckEvidence>,
    #[serde(default)]
    pub edits_observed: u32,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Confirmation {
    pub requirement: String,
    /// `false` revokes an earlier confirmation.
    pub confirmed: bool,
    pub at: String,
}

/// The current completion of a done task and its level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct TaskEvidence {
    pub task: String,
    pub level: TaskLevel,
    pub completion: Completion,
}

/// Spec §5.1: a passing check → verified; a verified commit or observed
/// edits → implemented; anything else (including no record) → claimed.
pub fn task_level(c: Option<&Completion>) -> TaskLevel {
    let Some(c) = c else {
        return TaskLevel::Claimed;
    };
    if c.checks.iter().any(|k| k.result == CheckResult::Pass) {
        TaskLevel::Verified
    } else if c.commits.iter().any(|k| k.verified) || c.edits_observed > 0 {
        TaskLevel::Implemented
    } else {
        TaskLevel::Claimed
    }
}
