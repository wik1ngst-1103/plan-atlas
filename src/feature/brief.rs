//! Compact views of a feature and its plan for `get_feature` with
//! `view: "summary"`: the same shape as the full view, without section
//! bodies, checklist items, document contents or task bodies. Agents read
//! the text they need with `get_requirements`, `get_doc` or `get_plan`.

use serde::Serialize;

use super::load::{Feature, FixPlanSummary};
use super::model::{FeatureMeta, Requirement, Step, Story};
use super::state::Derived;
use crate::evidence::TaskEvidence;
use crate::plan::{Effort, Gap, Model, Plan, Section, Task, TaskStatus, Warning};

#[derive(Debug, Serialize)]
pub struct SectionOutline {
    pub level: u8,
    pub title: String,
    pub anchor: String,
    pub children: Vec<SectionOutline>,
}

#[derive(Debug, Serialize)]
pub struct SpecBrief {
    pub stories: Vec<Story>,
    pub requirements: Vec<Requirement>,
    pub needs_clarification: u32,
    pub has_clarifications: bool,
    pub sections: Vec<SectionOutline>,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Serialize)]
pub struct ChecklistCount {
    pub domain: String,
    pub title: String,
    pub total: u32,
    pub ticked: u32,
}

#[derive(Debug, Serialize)]
pub struct DocRef {
    pub path: String,
    pub title: String,
    pub task: Option<String>,
    pub step: Option<Step>,
    pub tasks_hash: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct FeatureBrief {
    pub meta: FeatureMeta,
    pub spec: SpecBrief,
    pub plan_id: Option<String>,
    pub checklists: Vec<ChecklistCount>,
    pub docs: Vec<DocRef>,
    pub derived: Derived,
    pub has_constitution: bool,
    pub evidence: Vec<TaskEvidence>,
    pub fix_plans: Vec<FixPlanSummary>,
}

/// A task without its Markdown body.
#[derive(Debug, Serialize)]
pub struct TaskRef {
    pub id: String,
    pub name: String,
    pub complexity: Option<u8>,
    pub model: Option<Model>,
    pub effort: Option<Effort>,
    pub depends_on: Vec<String>,
    pub status: TaskStatus,
    pub tags: Vec<String>,
    pub story: Option<String>,
    pub covers: Vec<String>,
    pub converge: Option<u32>,
    pub gap: Option<Gap>,
}

#[derive(Debug, Serialize)]
pub struct PlanBrief {
    pub id: String,
    pub title: String,
    pub tags: Vec<String>,
    pub feature: Option<String>,
    pub fixes: Vec<String>,
    pub sections: Vec<SectionOutline>,
    pub tasks: Vec<TaskRef>,
    pub warnings: Vec<Warning>,
}

fn outline(sections: &[Section]) -> Vec<SectionOutline> {
    sections
        .iter()
        .map(|s| SectionOutline {
            level: s.level,
            title: s.title.clone(),
            anchor: s.anchor.clone(),
            children: outline(&s.children),
        })
        .collect()
}

pub fn feature_brief(f: &Feature) -> FeatureBrief {
    FeatureBrief {
        meta: f.meta.clone(),
        spec: SpecBrief {
            stories: f.spec.stories.clone(),
            requirements: f.spec.requirements.clone(),
            needs_clarification: f.spec.needs_clarification,
            has_clarifications: f.spec.has_clarifications,
            sections: outline(&f.spec.sections),
            warnings: f.spec.warnings.clone(),
        },
        plan_id: f.plan_id.clone(),
        checklists: f
            .checklists
            .iter()
            .map(|c| ChecklistCount {
                domain: c.domain.clone(),
                title: c.title.clone(),
                total: c.items.len() as u32,
                ticked: c.items.iter().filter(|i| i.checked).count() as u32,
            })
            .collect(),
        docs: f
            .docs
            .iter()
            .map(|d| DocRef {
                path: d.path.clone(),
                title: d.title.clone(),
                task: d.task.clone(),
                step: d.step,
                tasks_hash: d.tasks_hash.clone(),
            })
            .collect(),
        derived: f.derived.clone(),
        has_constitution: f.has_constitution,
        evidence: f.evidence.clone(),
        fix_plans: f.fix_plans.clone(),
    }
}

fn task_ref(t: &Task) -> TaskRef {
    TaskRef {
        id: t.id.clone(),
        name: t.name.clone(),
        complexity: t.complexity,
        model: t.model,
        effort: t.effort,
        depends_on: t.depends_on.clone(),
        status: t.status,
        tags: t.tags.clone(),
        story: t.story.clone(),
        covers: t.covers.clone(),
        converge: t.converge,
        gap: t.gap,
    }
}

pub fn plan_brief(p: &Plan) -> PlanBrief {
    PlanBrief {
        id: p.id.clone(),
        title: p.title.clone(),
        tags: p.tags.clone(),
        feature: p.feature.clone(),
        fixes: p.fixes.clone(),
        sections: outline(&p.sections),
        tasks: p.tasks.iter().map(task_ref).collect(),
        warnings: p.warnings.clone(),
    }
}
