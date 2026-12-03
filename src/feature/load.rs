//! Read a feature folder from disk into a `Feature` (spec, plan, checklists, docs).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::coverage::{CoverageCounts, derive_coverage};
use super::model::{Checklist, Doc, FeatureMeta, FeatureStatus, Spec, Step};
use super::parse::{parse_checklist, parse_doc, parse_spec};
use super::state::{Derived, derive};
use crate::evidence::{
    TaskEvidence, completions_path, confirmations_path, read_completions, read_confirmed,
    task_level,
};
use crate::plan::{Plan, TaskStatus, parse_plan, validate};
use crate::taxonomy::Taxonomy;

const SPEC_FILE: &str = "spec.md";
const PLAN_FILE: &str = "plan.md";
const CHECKLISTS_DIR: &str = "checklists";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Feature {
    pub meta: FeatureMeta,
    pub spec: Spec,
    pub plan_id: Option<String>,
    pub checklists: Vec<Checklist>,
    pub docs: Vec<Doc>,
    pub derived: Derived,
    #[ts(type = "string")]
    pub dir: PathBuf,
    pub has_constitution: bool,
    /// Current completion and level of each done task with one.
    #[serde(default)]
    pub evidence: Vec<TaskEvidence>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct FeatureSummary {
    pub id: String,
    pub project: String,
    pub feature: String,
    pub title: String,
    pub status: FeatureStatus,
    pub current: Option<Step>,
    /// Tasks of the linked plan.
    pub task_count: u32,
    pub done_count: u32,
    /// Some checklist (including requirements) still has unticked items.
    pub checklist_pending: bool,
    /// The proposed track is not confirmed yet.
    pub proposal_pending: bool,
    /// Requirement counts by state (spec §5.3).
    #[serde(default)]
    pub coverage: CoverageCounts,
}

fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

fn is_md(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()) == Some("md")
}

/// Visible entries of `dir`, sorted by name; empty if `dir` is missing.
fn visible_entries(dir: &Path) -> Result<Vec<(String, PathBuf)>> {
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e).with_context(|| format!("reading {}", dir.display())),
    };
    let mut out = Vec::new();
    for entry in rd {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !is_hidden(&name) {
            out.push((name, entry.path()));
        }
    }
    out.sort();
    Ok(out)
}

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).with_context(|| format!("reading {}", path.display()))
}

/// Every `.md` under `dir` (recursive) except spec.md, plan.md and checklists/
/// at the top level. `rel` is the '/'-joined prefix of `dir` within the feature.
fn collect_docs(dir: &Path, rel: &str, out: &mut Vec<Doc>) -> Result<()> {
    for (name, path) in visible_entries(dir)? {
        let top = rel.is_empty();
        let child_rel = if top {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        // Never follow symlinked dirs: a loop (e.g. `docs/up -> ..`) recurses forever.
        let is_link = std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink());
        if path.is_dir() {
            if !is_link && !(top && name == CHECKLISTS_DIR) {
                collect_docs(&path, &child_rel, out)?;
            }
        } else if is_md(&path) && !(top && (name == SPEC_FILE || name == PLAN_FILE)) {
            out.push(parse_doc(&read(&path)?, &child_rel));
        }
    }
    Ok(())
}

/// Reads spec.md, plan.md (via plan::parse_plan + validate), checklists/*.md, other docs.
pub fn load_feature(tax: &Taxonomy, dir: &Path) -> Result<(Feature, Option<Plan>)> {
    let mut spec = parse_spec(&read(&dir.join(SPEC_FILE))?, dir);

    let plan_path = dir.join(PLAN_FILE);
    let plan = if plan_path.is_file() {
        let mut plan = parse_plan(&read(&plan_path)?, &plan_path);
        let extra = validate(&plan, tax);
        plan.warnings.extend(extra);
        Some(plan)
    } else {
        None
    };

    let mut checklists = Vec::new();
    for (_, path) in visible_entries(&dir.join(CHECKLISTS_DIR))? {
        if path.is_file() && is_md(&path) {
            let domain = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            checklists.push(parse_checklist(&read(&path)?, &domain));
        }
    }
    checklists.sort_by(|a, b| a.domain.cmp(&b.domain));

    let mut docs = Vec::new();
    collect_docs(dir, "", &mut docs)?;
    docs.sort_by(|a, b| a.path.cmp(&b.path));

    let mut derived = derive(&spec, plan.as_ref(), &checklists, &docs);

    // Evidence (spec §4): read warnings go to the plan, or the spec without one.
    let mut plan = plan;
    let completions = match plan.as_mut() {
        Some(p) => {
            let (map, warnings) = read_completions(&completions_path(&plan_path, &p.id));
            p.warnings.extend(warnings);
            map
        }
        None => Default::default(),
    };
    let (confirmed, warnings) = read_confirmed(&confirmations_path(dir));
    match plan.as_mut() {
        Some(p) => p.warnings.extend(warnings),
        None => spec.warnings.extend(warnings),
    }
    derived.coverage = derive_coverage(&spec, plan.as_ref(), &completions, &confirmed);
    let evidence = task_evidence(plan.as_ref(), &completions);
    let has_constitution = dir
        .parent()
        .is_some_and(|p| p.join("constitution.md").is_file());
    let feature = Feature {
        meta: spec.meta.clone(),
        spec,
        plan_id: plan.as_ref().map(|p| p.id.clone()),
        checklists,
        docs,
        derived,
        dir: dir.to_path_buf(),
        has_constitution,
        evidence,
    };
    Ok((feature, plan))
}

/// Current completion and level of each done task that has one, in plan order.
pub fn task_evidence(
    plan: Option<&Plan>,
    completions: &std::collections::BTreeMap<String, crate::evidence::Completion>,
) -> Vec<TaskEvidence> {
    plan.map(|p| p.tasks.as_slice())
        .unwrap_or(&[])
        .iter()
        .filter(|t| t.status == TaskStatus::Done)
        .filter_map(|t| {
            let c = completions.get(&t.id)?;
            Some(TaskEvidence {
                task: t.id.clone(),
                level: task_level(Some(c)),
                completion: c.clone(),
            })
        })
        .collect()
}

impl Feature {
    /// Summary with task counts from the linked plan (`(total, done)`).
    pub fn summary(&self, task_count: u32, done_count: u32) -> FeatureSummary {
        FeatureSummary {
            id: self.meta.id.clone(),
            project: self.meta.project.clone(),
            feature: self.meta.feature.clone(),
            title: self.meta.title.clone(),
            status: self.meta.status,
            current: self.derived.current,
            task_count,
            done_count,
            checklist_pending: !self.derived.gate_open,
            proposal_pending: !self.meta.track.confirmed,
            coverage: self.derived.coverage.counts.clone(),
        }
    }
}
