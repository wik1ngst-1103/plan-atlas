//! Workflow step state, derived purely from a feature's files (spec §5).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::coverage::Coverage;
use super::model::{Checklist, Doc, OptStep, Spec, Step};
use crate::plan::model::{Plan, TaskStatus};

/// Checklist domain excluded from the checklist *step* (still counts for the gate).
const REQUIREMENTS: &str = "requirements";
const ANALYSIS_DOC: &str = "analysis.md";

const ORDER: [Step; 8] = [
    Step::Specify,
    Step::Clarify,
    Step::Plan,
    Step::Checklist,
    Step::Tasks,
    Step::Analyze,
    Step::Implement,
    Step::Converge,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub enum StepState {
    Skipped,
    Todo,
    Active,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub enum StepFlag {
    ChecklistPending,
    ClarifyPending,
    AnalysisStale,
    ProposalPending,
    /// The last converge round found no gaps, but some requirements are not verified.
    EvidencePending,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct StepView {
    pub step: Step,
    pub state: StepState,
    pub enabled: bool,
    /// Why an optional step was skipped (from `track.reasons`).
    pub reason: Option<String>,
    pub flags: Vec<StepFlag>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Derived {
    /// Always 8 entries, in `Step` order.
    pub steps: Vec<StepView>,
    pub current: Option<Step>,
    /// Every checklist, including `requirements.md`, is fully ticked.
    pub gate_open: bool,
    /// Requirement states from evidence; filled in by `load_feature`.
    #[serde(default)]
    pub coverage: Coverage,
}

/// blake3 hex of the task set: for each task in order
/// `"id|name|depends_on,..|covers,..\n"`; status excluded.
pub fn tasks_hash(plan: &Plan) -> String {
    let mut h = blake3::Hasher::new();
    for t in &plan.tasks {
        let line = format!(
            "{}|{}|{}|{}\n",
            t.id,
            t.name,
            t.depends_on.join(","),
            t.covers.join(",")
        );
        h.update(line.as_bytes());
    }
    h.finalize().to_hex().to_string()
}

fn opt_step(step: Step) -> Option<OptStep> {
    match step {
        Step::Clarify => Some(OptStep::Clarify),
        Step::Checklist => Some(OptStep::Checklist),
        Step::Analyze => Some(OptStep::Analyze),
        _ => None,
    }
}

fn reason_key(step: Step) -> &'static str {
    match step {
        Step::Clarify => "clarify",
        Step::Checklist => "checklist",
        _ => "analyze",
    }
}

/// Has items and every one is ticked (an empty checklist is not ticked).
fn fully_ticked(c: &Checklist) -> bool {
    !c.items.is_empty() && c.items.iter().all(|i| i.checked)
}

pub fn derive(spec: &Spec, plan: Option<&Plan>, checklists: &[Checklist], docs: &[Doc]) -> Derived {
    let track = &spec.meta.track;
    let tasks = plan.map(|p| p.tasks.as_slice()).unwrap_or(&[]);
    let last_round = spec.meta.converge.last();
    let last_gaps = last_round.map(|r| r.gaps);
    let all_tasks_done = !tasks.is_empty() && tasks.iter().all(|t| t.status == TaskStatus::Done);

    let mut steps: Vec<StepView> = ORDER
        .iter()
        .map(|&step| {
            let mut flags = Vec::new();
            if let Some(opt) = opt_step(step)
                && !track.proposed.contains(&opt)
            {
                return StepView {
                    step,
                    state: StepState::Skipped,
                    enabled: false,
                    reason: track.reasons.get(reason_key(step)).cloned(),
                    flags,
                };
            }
            let state = match step {
                Step::Specify => {
                    if track.confirmed || track.confirmed_at.is_some() {
                        if !track.confirmed {
                            flags.push(StepFlag::ProposalPending);
                        }
                        StepState::Done
                    } else {
                        StepState::Active
                    }
                }
                Step::Clarify => match (spec.has_clarifications, spec.needs_clarification) {
                    (true, 0) => StepState::Done,
                    (true, _) => StepState::Active,
                    (false, _) => StepState::Todo,
                },
                Step::Plan => done_or_todo(plan.is_some()),
                Step::Checklist => {
                    let domain: Vec<&Checklist> = checklists
                        .iter()
                        .filter(|c| c.domain != REQUIREMENTS)
                        .collect();
                    if domain.iter().all(|c| c.items.is_empty()) {
                        StepState::Todo
                    } else if domain.iter().all(|c| fully_ticked(c)) {
                        StepState::Done
                    } else {
                        StepState::Active
                    }
                }
                Step::Tasks => done_or_todo(!tasks.is_empty()),
                Step::Analyze => match docs.iter().find(|d| d.path == ANALYSIS_DOC) {
                    Some(doc) => {
                        let current = plan.map(tasks_hash);
                        if doc.tasks_hash != current {
                            flags.push(StepFlag::AnalysisStale);
                        }
                        StepState::Done
                    }
                    None => StepState::Todo,
                },
                Step::Implement => {
                    if all_tasks_done {
                        StepState::Done
                    } else if tasks.iter().any(|t| t.status != TaskStatus::Todo) {
                        StepState::Active
                    } else {
                        StepState::Todo
                    }
                }
                Step::Converge => match last_round {
                    Some(r) if r.gaps == 0 && r.unverified == 0 => StepState::Done,
                    Some(r) => {
                        if r.gaps == 0 {
                            flags.push(StepFlag::EvidencePending);
                        }
                        StepState::Active
                    }
                    None => StepState::Todo,
                },
            };
            StepView {
                step,
                state,
                enabled: true,
                reason: None,
                flags,
            }
        })
        .collect();

    let open_task = tasks.iter().any(|t| t.status != TaskStatus::Done);
    let current = current_step(&steps, last_gaps, open_task);

    if let Some(cur) = current {
        for v in steps.iter_mut() {
            if v.step >= cur || !v.enabled || v.state == StepState::Done {
                continue;
            }
            match v.step {
                Step::Clarify => v.flags.push(StepFlag::ClarifyPending),
                Step::Checklist => v.flags.push(StepFlag::ChecklistPending),
                _ => {}
            }
        }
    }

    Derived {
        steps,
        current,
        gate_open: checklists.iter().all(fully_ticked),
        coverage: Coverage::default(),
    }
}

fn done_or_todo(done: bool) -> StepState {
    if done {
        StepState::Done
    } else {
        StepState::Todo
    }
}

/// Furthest enabled step with activity; if it is done, the next enabled step.
/// Loop exception: converge still has gaps and a task is open → implement.
fn current_step(steps: &[StepView], last_gaps: Option<u32>, open_task: bool) -> Option<Step> {
    if matches!(last_gaps, Some(g) if g > 0) && open_task {
        return Some(Step::Implement);
    }
    let idx = steps
        .iter()
        .rposition(|v| v.enabled && matches!(v.state, StepState::Active | StepState::Done))?;
    if steps[idx].state == StepState::Active {
        return Some(steps[idx].step);
    }
    let next = steps[idx + 1..].iter().find(|v| v.enabled).map(|v| v.step);
    Some(next.unwrap_or(steps[idx].step))
}
