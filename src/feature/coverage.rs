//! Requirement coverage derived from evidence (spec §5). Pure: takes the
//! spec, the plan and the evidence read from disk; nothing is stored.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::model::Spec;
use crate::evidence::{Completion, TaskLevel, task_level};
use crate::plan::{Plan, TaskStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub enum ReqState {
    /// No task covers it.
    Uncovered,
    /// A covering task is not done yet.
    Planned,
    /// Every covering task is done, but at least one has nothing checkable.
    Claimed,
    /// Every covering task is done with real changes, no passing check seen.
    Implemented,
    /// Every covering task had a passing check, or the user confirmed it.
    Verified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct ReqCoverage {
    pub id: String,
    pub state: ReqState,
    /// Covering task ids, in plan order.
    pub tasks: Vec<String>,
    /// The user's latest confirmation is `confirmed: true`.
    pub confirmed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct CoverageCounts {
    pub uncovered: u32,
    pub planned: u32,
    pub claimed: u32,
    pub implemented: u32,
    pub verified: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Coverage {
    /// One entry per spec requirement, in spec order.
    pub requirements: Vec<ReqCoverage>,
    pub counts: CoverageCounts,
}

impl Coverage {
    /// Requirements not in state `Verified`.
    pub fn unverified(&self) -> u32 {
        self.requirements
            .iter()
            .filter(|r| r.state != ReqState::Verified)
            .count() as u32
    }
}

/// Spec §5.2, first matching row wins. A done task counts for a requirement
/// at the level of its current completion only if that completion's `covers`
/// snapshot names the requirement; otherwise it is `Claimed`.
pub fn derive_coverage(
    spec: &Spec,
    plan: Option<&Plan>,
    completions: &BTreeMap<String, Completion>,
    confirmed: &BTreeSet<String>,
) -> Coverage {
    let tasks = plan.map(|p| p.tasks.as_slice()).unwrap_or(&[]);
    let mut cov = Coverage::default();
    for req in &spec.requirements {
        let id = req.id.as_str();
        let covering: Vec<_> = tasks
            .iter()
            .filter(|t| t.covers.iter().any(|c| c == id))
            .collect();
        let is_confirmed = confirmed.contains(id);
        let state = if is_confirmed {
            ReqState::Verified
        } else if covering.is_empty() {
            ReqState::Uncovered
        } else if covering.iter().any(|t| t.status != TaskStatus::Done) {
            ReqState::Planned
        } else {
            let lowest = covering
                .iter()
                .map(|t| {
                    let c = completions
                        .get(&t.id)
                        .filter(|c| c.covers.iter().any(|x| x == id));
                    task_level(c)
                })
                .min()
                .unwrap_or(TaskLevel::Claimed);
            match lowest {
                TaskLevel::Claimed => ReqState::Claimed,
                TaskLevel::Implemented => ReqState::Implemented,
                TaskLevel::Verified => ReqState::Verified,
            }
        };
        let counter = match state {
            ReqState::Uncovered => &mut cov.counts.uncovered,
            ReqState::Planned => &mut cov.counts.planned,
            ReqState::Claimed => &mut cov.counts.claimed,
            ReqState::Implemented => &mut cov.counts.implemented,
            ReqState::Verified => &mut cov.counts.verified,
        };
        *counter += 1;
        cov.requirements.push(ReqCoverage {
            id: req.id.clone(),
            state,
            tasks: covering.iter().map(|t| t.id.clone()).collect(),
            confirmed: is_confirmed,
        });
    }
    cov
}
