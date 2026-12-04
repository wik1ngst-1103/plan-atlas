//! Requirement coverage derived from evidence (spec §5). Pure: takes the
//! spec, the plan and the evidence read from disk; nothing is stored.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::model::Spec;
use crate::evidence::{Completion, TaskLevel, task_level};
use crate::lineage::{parse_req_ref, rfc3339_nanos};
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
    /// Covering task ids, in plan order; tasks of fix plans follow as
    /// `<plan id>/<task id>`.
    pub tasks: Vec<String>,
    /// The user's latest confirmation is `confirmed: true`.
    pub confirmed: bool,
    /// Ids of the fix plans pointing at this requirement, in plan-id order
    /// (spec-lineage §5.2).
    #[serde(default)]
    pub fix_plans: Vec<String>,
    /// When the requirement's text last changed after the spec was locked;
    /// evidence older than this is not counted (spec-lineage §6).
    #[serde(default)]
    pub changed_at: Option<String>,
}

/// A fix plan of the feature and its evidence (spec-lineage §5.2).
#[derive(Debug, Clone, Copy)]
pub struct FixPlan<'a> {
    pub plan: &'a Plan,
    pub completions: &'a BTreeMap<String, Completion>,
}

impl FixPlan<'_> {
    /// Whether `fixes` names requirement `req` (of whatever feature: the
    /// caller passes only the feature's own fix plans).
    fn fixes(&self, req: &str) -> bool {
        self.plan
            .fixes
            .iter()
            .filter_map(|f| parse_req_ref(f))
            .any(|r| r.req == req)
    }
}

/// A fix plan is open while it has a task not `done`, or no task at all.
pub fn fix_plan_is_open(plan: &Plan) -> bool {
    plan.tasks.is_empty() || plan.tasks.iter().any(|t| t.status != TaskStatus::Done)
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

/// Evidence spec §5.2, first matching row wins. A done task counts for a
/// requirement at the level of its current completion only if that
/// completion's `covers` snapshot names the requirement; otherwise it is
/// `Claimed`.
///
/// Spec-lineage §5.2 on top: a requirement named by an open fix plan is
/// `Planned`, above every row (human confirmation included). Once all its fix
/// plans are finished, every task of them counts as covering it (their
/// `covers` is not consulted), next to the main plan's covering tasks.
///
/// Spec-lineage §6: a completion counts for requirement R only if its `at`
/// is not earlier than `changed_at[R]`; an older one makes the task `Claimed`
/// for R.
pub fn derive_coverage(
    spec: &Spec,
    plan: Option<&Plan>,
    completions: &BTreeMap<String, Completion>,
    confirmed: &BTreeSet<String>,
    fix_plans: &[FixPlan<'_>],
    changed_at: &BTreeMap<String, String>,
) -> Coverage {
    let tasks = plan.map(|p| p.tasks.as_slice()).unwrap_or(&[]);
    let mut cov = Coverage::default();
    for req in &spec.requirements {
        let id = req.id.as_str();
        let covering: Vec<_> = tasks
            .iter()
            .filter(|t| t.covers.iter().any(|c| c == id))
            .collect();
        let mut fixes: Vec<&FixPlan<'_>> = fix_plans.iter().filter(|f| f.fixes(id)).collect();
        fixes.sort_by(|a, b| a.plan.id.cmp(&b.plan.id));
        let fix_open = fixes.iter().any(|f| fix_plan_is_open(f.plan));
        let fix_tasks: Vec<_> = fixes
            .iter()
            .flat_map(|f| f.plan.tasks.iter().map(move |t| (f, t)))
            .collect();
        let since = changed_at.get(id);
        let fresh = |c: &&Completion| match since {
            None => true,
            Some(at) => matches!(
                (rfc3339_nanos(&c.at), rfc3339_nanos(at)),
                (Some(done), Some(changed)) if done >= changed
            ),
        };
        let is_confirmed = confirmed.contains(id);
        let state = if fix_open {
            ReqState::Planned
        } else if is_confirmed {
            ReqState::Verified
        } else if covering.is_empty() && fix_tasks.is_empty() {
            ReqState::Uncovered
        } else if covering.iter().any(|t| t.status != TaskStatus::Done) {
            ReqState::Planned
        } else {
            let main = covering.iter().map(|t| {
                let c = completions
                    .get(&t.id)
                    .filter(|c| c.covers.iter().any(|x| x == id))
                    .filter(fresh);
                task_level(c)
            });
            let fixed = fix_tasks
                .iter()
                .map(|(f, t)| task_level(f.completions.get(&t.id).filter(fresh)));
            let lowest = main.chain(fixed).min().unwrap_or(TaskLevel::Claimed);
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
            tasks: covering
                .iter()
                .map(|t| t.id.clone())
                .chain(
                    fix_tasks
                        .iter()
                        .map(|(f, t)| format!("{}/{}", f.plan.id, t.id)),
                )
                .collect(),
            confirmed: is_confirmed,
            fix_plans: fixes.iter().map(|f| f.plan.id.clone()).collect(),
            changed_at: since.cloned(),
        });
    }
    cov
}
