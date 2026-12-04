//! Resume brief (spec-lineage §7.1): where the work stands, derived from the
//! spec, plan, docs and evidence on disk (and the git repo when given). No
//! conversation history, no state of its own.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::config::Paths;
use crate::evidence::{Completion, TaskLevel, completions_path, read_completions, task_level};
use crate::feature::coverage::{CoverageCounts, ReqState, fix_plan_is_open};
use crate::feature::{Feature, FeatureKind, FeatureStatus, SpecChange, Step, StepFlag};
use crate::lineage::{fixes_target, parse_req_ref, rfc3339_nanos};
use crate::ops::OpError;
use crate::plan::{Plan, TaskStatus};
use crate::store::Store;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub enum WorkKind {
    Feature,
    Small,
    Fix,
    Unlinked,
}

/// One item of the project's open work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct OpenWork {
    pub id: String,
    pub kind: WorkKind,
    pub title: String,
    pub step: Option<Step>,
    pub done: u32,
    pub total: u32,
    /// Latest completion time of the item's evidence, else its creation date.
    pub last_activity: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Group {
    /// The tasks' `story`, or "—" for tasks without one.
    pub label: String,
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Position {
    /// 1-based.
    pub group_index: u32,
    pub group_count: u32,
    pub task: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Progress {
    pub done: u32,
    pub total: u32,
    pub groups: Vec<Group>,
    /// The first task in plan order that is not done; None when all are.
    pub position: Option<Position>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct InProgress {
    pub task: String,
    /// `docs/handoff-<task>.md` when the feature has it: the agent's own
    /// note, not verified fact (spec-lineage §7.3).
    pub handoff_doc: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct DoneTask {
    pub task: String,
    pub at: String,
    pub level: TaskLevel,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct LostCommit {
    pub task: String,
    pub sha: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct TruthCheck {
    /// Done tasks whose evidence is only `claimed`, in plan order.
    pub claimed_done: Vec<String>,
    /// Commits once recorded verified that the repository no longer has.
    pub lost_commits: Vec<LostCommit>,
    /// Requirements not verified, by state (`verified` is always 0).
    pub open_requirements: CoverageCounts,
    pub gate_open: bool,
    pub flags: Vec<StepFlag>,
    pub spec_changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct SpecRef {
    pub feature_id: String,
    pub title: String,
    pub kind: FeatureKind,
    pub path: String,
    /// Spec changes later than the item's latest completion.
    pub changes_since: Vec<SpecChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct WorkDetail {
    pub id: String,
    pub kind: WorkKind,
    pub spec: Option<SpecRef>,
    pub step: Option<Step>,
    pub progress: Progress,
    pub in_progress: Vec<InProgress>,
    pub last_done: Vec<DoneTask>,
    pub next: Vec<String>,
    pub open_fixes: Vec<String>,
    pub truth_check: TruthCheck,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct ResumeBrief {
    pub project: String,
    pub open: Vec<OpenWork>,
    pub selected: Option<WorkDetail>,
    pub instructions: Vec<String>,
}

const NO_STORY: &str = "—";
const LAST_DONE: usize = 3;
const MAX_COMMITS: usize = 20;

/// `id`: a feature id or plan id; None selects the only open item, if there
/// is exactly one. `cwd`: the repository to re-check commits in (None =
/// `lost_commits` empty).
pub fn build_resume(
    store: &Store,
    _paths: &Paths,
    project: &str,
    id: Option<&str>,
    cwd: Option<&Path>,
) -> Result<ResumeBrief, OpError> {
    let open = open_work(store, project)?;
    let selected = match id {
        Some(id) => Some(detail(store, id, cwd)?),
        None if open.len() == 1 => match detail(store, &open[0].id, cwd) {
            Ok(d) => Some(d),
            // A fix plan whose feature is gone is listed but has no detail.
            Err(OpError::NotFound(_)) => None,
            Err(e) => return Err(e),
        },
        None => None,
    };
    let instructions = instructions(open.len(), selected.as_ref());
    Ok(ResumeBrief {
        project: project.to_string(),
        open,
        selected,
        instructions,
    })
}

fn internal(e: impl std::fmt::Display) -> OpError {
    OpError::internal(e)
}

/// Completions of a plan's tasks, read from its evidence file.
fn completions(plan: &Plan) -> BTreeMap<String, Completion> {
    read_completions(&completions_path(&plan.source_path, &plan.id)).0
}

/// RFC 3339 time or `YYYY-MM-DD` date (midnight UTC), as a sortable key.
fn time_key(s: &str) -> Option<i128> {
    rfc3339_nanos(s).or_else(|| rfc3339_nanos(&format!("{}T00:00:00Z", s.trim())))
}

/// Latest completion of a task that is currently done.
fn latest_completion<'a>(
    plan: &Plan,
    comps: &'a BTreeMap<String, Completion>,
) -> Option<&'a Completion> {
    done_completions(plan, comps)
        .into_iter()
        .max_by_key(|c| time_key(&c.at))
}

fn done_completions<'a>(
    plan: &Plan,
    comps: &'a BTreeMap<String, Completion>,
) -> Vec<&'a Completion> {
    plan.tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Done)
        .filter_map(|t| comps.get(&t.id))
        .collect()
}

fn counts(plan: Option<&Plan>) -> (u32, u32) {
    let tasks = plan.map(|p| p.tasks.as_slice()).unwrap_or(&[]);
    let done = tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Done)
        .count();
    (done as u32, tasks.len() as u32)
}

fn feature_kind(f: &Feature) -> WorkKind {
    match f.meta.kind {
        FeatureKind::Small => WorkKind::Small,
        FeatureKind::Feature => WorkKind::Feature,
    }
}

fn activity(plan: Option<&Plan>, created: Option<&str>) -> Option<String> {
    plan.and_then(|p| latest_completion(p, &completions(p)).map(|c| c.at.clone()))
        .or_else(|| created.map(str::to_string))
}

/// Open fix plans, and features / small specs not converged that have no
/// open fix plan; most recent activity first, ties by id.
fn open_work(store: &Store, project: &str) -> Result<Vec<OpenWork>, OpError> {
    let mut out = Vec::new();
    let mut fixed: BTreeSet<String> = BTreeSet::new();
    for plan in store.fix_plans_in_project(project).map_err(internal)? {
        if !fix_plan_is_open(&plan) {
            continue;
        }
        if let Some(target) = fixes_target(&plan.fixes) {
            fixed.insert(target);
        }
        let (done, total) = counts(Some(&plan));
        out.push(OpenWork {
            id: plan.id.clone(),
            kind: WorkKind::Fix,
            title: plan.title.clone(),
            step: None,
            done,
            total,
            last_activity: activity(Some(&plan), plan.created.as_deref()),
        });
    }
    for s in store.list_features(Some(project)).map_err(internal)? {
        if s.status == FeatureStatus::Converged || fixed.contains(&s.id) {
            continue;
        }
        let Some(f) = store.get_feature(&s.id).map_err(internal)? else {
            continue;
        };
        let plan = main_plan(store, &f)?;
        out.push(OpenWork {
            id: f.meta.id.clone(),
            kind: feature_kind(&f),
            title: f.meta.title.clone(),
            step: f.derived.current,
            done: s.done_count,
            total: s.task_count,
            last_activity: activity(plan.as_ref(), f.meta.created.as_deref()),
        });
    }
    out.sort_by(|a, b| {
        let ka = a.last_activity.as_deref().and_then(time_key);
        let kb = b.last_activity.as_deref().and_then(time_key);
        kb.cmp(&ka).then_with(|| a.id.cmp(&b.id))
    });
    Ok(out)
}

fn main_plan(store: &Store, f: &Feature) -> Result<Option<Plan>, OpError> {
    match &f.plan_id {
        Some(id) => store.get_plan(id).map_err(internal),
        None => Ok(None),
    }
}

fn not_found(id: &str) -> OpError {
    OpError::NotFound(format!("no feature or plan with id {id}"))
}

fn detail(store: &Store, id: &str, cwd: Option<&Path>) -> Result<WorkDetail, OpError> {
    if let Some(f) = store.get_feature(id).map_err(internal)? {
        return feature_detail(store, &f, cwd);
    }
    let plan = store
        .get_plan(id)
        .map_err(internal)?
        .ok_or_else(|| not_found(id))?;
    if !plan.fixes.is_empty() {
        let target = fixes_target(&plan.fixes).ok_or_else(|| {
            OpError::NotFound(format!(
                "fix plan {id} does not point at a single feature; its fixes are invalid"
            ))
        })?;
        let f = store
            .get_feature(&target)
            .map_err(internal)?
            .ok_or_else(|| {
                OpError::NotFound(format!(
                    "fix plan {id} points at {target}, which no longer exists"
                ))
            })?;
        return Ok(fix_detail(&plan, &f, cwd));
    }
    // A feature's own plan resumes as its feature.
    if plan.feature.is_some()
        && let Some(dir) = plan.source_path.parent()
        && let Some(fid) = store.feature_id_at_dir(dir).map_err(internal)?
        && let Some(f) = store.get_feature(&fid).map_err(internal)?
    {
        return feature_detail(store, &f, cwd);
    }
    Ok(plan_detail(&plan, WorkKind::Unlinked, None, None, cwd))
}

fn feature_detail(store: &Store, f: &Feature, cwd: Option<&Path>) -> Result<WorkDetail, OpError> {
    let plan = main_plan(store, f)?;
    let empty;
    let p = match &plan {
        Some(p) => p,
        None => {
            empty = empty_plan(f);
            &empty
        }
    };
    let mut d = plan_detail(p, feature_kind(f), Some(f), None, cwd);
    d.id = f.meta.id.clone();
    d.step = f.derived.current;
    d.open_fixes = store
        .fix_plans_for(&f.meta.id)
        .map_err(internal)?
        .into_iter()
        .filter(fix_plan_is_open)
        .map(|p| p.id)
        .collect();
    Ok(d)
}

/// Stands in for a feature that has no plan.md yet: no tasks, no evidence.
fn empty_plan(f: &Feature) -> Plan {
    Plan {
        id: String::new(),
        project: f.meta.project.clone(),
        title: f.meta.title.clone(),
        tags: Vec::new(),
        related: Vec::new(),
        created: None,
        feature: Some(f.meta.feature.clone()),
        fixes: Vec::new(),
        sections: Vec::new(),
        tasks: Vec::new(),
        structured: false,
        source_path: f.dir.join("plan.md"),
        content_hash: String::new(),
        warnings: Vec::new(),
    }
}

fn fix_detail(plan: &Plan, target: &Feature, cwd: Option<&Path>) -> WorkDetail {
    let reqs: BTreeSet<String> = plan
        .fixes
        .iter()
        .filter_map(|f| parse_req_ref(f))
        .map(|r| r.req)
        .collect();
    plan_detail(plan, WorkKind::Fix, Some(target), Some(&reqs), cwd)
}

/// Detail from one plan. `spec_of`: the feature whose spec the work follows;
/// `only`: count only these requirements (a fix plan's).
fn plan_detail(
    plan: &Plan,
    kind: WorkKind,
    spec_of: Option<&Feature>,
    only: Option<&BTreeSet<String>>,
    cwd: Option<&Path>,
) -> WorkDetail {
    let comps = completions(plan);
    let done: BTreeSet<&str> = plan
        .tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Done)
        .map(|t| t.id.as_str())
        .collect();

    let in_progress = plan
        .tasks
        .iter()
        .filter(|t| t.status == TaskStatus::InProgress)
        .map(|t| {
            let doc = format!("docs/handoff-{}.md", t.id);
            InProgress {
                task: t.id.clone(),
                handoff_doc: spec_of
                    .filter(|_| kind != WorkKind::Fix)
                    .filter(|f| f.docs.iter().any(|d| d.path == doc))
                    .map(|_| doc),
            }
        })
        .collect();

    let mut finished = done_completions(plan, &comps);
    finished.sort_by_key(|c| std::cmp::Reverse(time_key(&c.at)));
    let last_done = finished
        .iter()
        .take(LAST_DONE)
        .map(|c| DoneTask {
            task: c.task.clone(),
            at: c.at.clone(),
            level: task_level(Some(c)),
            note: c.note.clone(),
        })
        .collect();

    let next = plan
        .tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Todo)
        .filter(|t| t.depends_on.iter().all(|d| done.contains(d.as_str())))
        .map(|t| t.id.clone())
        .collect();

    let claimed_done = plan
        .tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Done)
        .filter(|t| task_level(comps.get(&t.id)) == TaskLevel::Claimed)
        .map(|t| t.id.clone())
        .collect();

    let lost_commits = cwd.map_or_else(Vec::new, |cwd| lost_commits(&finished, cwd));

    let latest = finished.first().and_then(|c| time_key(&c.at));
    let changes_since: Vec<SpecChange> = spec_of
        .map(|f| {
            f.meta
                .changes
                .iter()
                .filter(|c| match latest {
                    None => true,
                    Some(l) => time_key(&c.at).is_some_and(|at| at > l),
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    let mut open_requirements = CoverageCounts::default();
    let (mut gate_open, mut flags) = (false, Vec::new());
    if let Some(f) = spec_of {
        for r in &f.derived.coverage.requirements {
            if only.is_some_and(|o| !o.contains(&r.id)) {
                continue;
            }
            match r.state {
                ReqState::Uncovered => open_requirements.uncovered += 1,
                ReqState::Planned => open_requirements.planned += 1,
                ReqState::Claimed => open_requirements.claimed += 1,
                ReqState::Implemented => open_requirements.implemented += 1,
                ReqState::Verified => {}
            }
        }
        gate_open = f.derived.gate_open;
        if kind != WorkKind::Fix {
            for s in &f.derived.steps {
                for fl in &s.flags {
                    if !flags.contains(fl) {
                        flags.push(*fl);
                    }
                }
            }
        }
    }

    let spec = spec_of.map(|f| SpecRef {
        feature_id: f.meta.id.clone(),
        title: f.meta.title.clone(),
        kind: f.meta.kind,
        path: f.dir.join("spec.md").to_string_lossy().into_owned(),
        changes_since: changes_since.clone(),
    });

    WorkDetail {
        id: plan.id.clone(),
        kind,
        spec,
        step: None,
        progress: progress(plan),
        in_progress,
        last_done,
        next,
        open_fixes: Vec::new(),
        truth_check: TruthCheck {
            claimed_done,
            lost_commits,
            open_requirements,
            gate_open,
            flags,
            spec_changed: !changes_since.is_empty(),
        },
    }
}

/// The 20 most recent commits recorded verified in the repository containing
/// `cwd`, re-checked there. A commit recorded in another repository (or with
/// none) cannot be judged from here and is left out (review I-2).
fn lost_commits(finished_newest_first: &[&Completion], cwd: &Path) -> Vec<LostCommit> {
    let Some(root) = crate::evidence::verify::repo_root(cwd) else {
        return Vec::new();
    };
    finished_newest_first
        .iter()
        .flat_map(|c| c.commits.iter().filter(|k| k.verified).map(move |k| (c, k)))
        .filter(|(_, k)| k.repo.as_deref() == Some(root.as_str()))
        .take(MAX_COMMITS)
        .filter(|(_, k)| !crate::evidence::verify::verify_commit(cwd, &k.sha).verified)
        .map(|(c, k)| LostCommit {
            task: c.task.clone(),
            sha: k.sha.clone(),
        })
        .collect()
}

fn progress(plan: &Plan) -> Progress {
    let mut groups: Vec<Group> = Vec::new();
    let mut position = None;
    for t in &plan.tasks {
        let label = t.story.as_deref().unwrap_or(NO_STORY);
        let i = match groups.iter().position(|g| g.label == label) {
            Some(i) => i,
            None => {
                groups.push(Group {
                    label: label.to_string(),
                    done: 0,
                    total: 0,
                });
                groups.len() - 1
            }
        };
        groups[i].total += 1;
        if t.status == TaskStatus::Done {
            groups[i].done += 1;
        } else if position.is_none() {
            position = Some((i, t.id.clone()));
        }
    }
    let (done, total) = counts(Some(plan));
    let group_count = groups.len() as u32;
    Progress {
        done,
        total,
        groups,
        position: position.map(|(i, task)| Position {
            group_index: i as u32 + 1,
            group_count,
            task,
        }),
    }
}

/// Fixed sentences by state, in the order of spec-lineage §7.2.
fn instructions(open_count: usize, sel: Option<&WorkDetail>) -> Vec<String> {
    let mut out = Vec::new();
    let Some(d) = sel else {
        if open_count > 1 {
            out.push(
                "Several items are open: ask the user which one to continue, then call resume \
                 with its id."
                    .to_string(),
            );
        }
        return out;
    };
    if let Some(spec) = &d.spec {
        out.push(format!(
            "Re-read the spec with get_feature(\"{}\") before working, and follow its \
             requirements word for word, not from memory.",
            spec.feature_id
        ));
    }
    if !d.open_fixes.is_empty() {
        out.push(format!(
            "This feature has an open fix plan ({}): continue that fix plan first (call resume \
             with its id).",
            d.open_fixes.join(", ")
        ));
    }
    if d.truth_check.spec_changed {
        out.push(
            "The spec changed after the last completed task: read the listed changes and check \
             that the current task still matches the spec."
                .to_string(),
        );
    }
    for t in &d.truth_check.claimed_done {
        out.push(format!(
            "{t} is done but only claimed: run its check, then complete it again with evidence."
        ));
    }
    if !d.truth_check.lost_commits.is_empty() {
        let shas: Vec<&str> = d
            .truth_check
            .lost_commits
            .iter()
            .map(|c| c.sha.as_str())
            .collect();
        out.push(format!(
            "Commits recorded as verified are gone from the repository ({}): re-verify that work.",
            shas.join(", ")
        ));
    }
    if let Some(ip) = d.in_progress.first() {
        let mut s = format!("Continue {} first: it is in progress.", ip.task);
        if let Some(doc) = &ip.handoff_doc {
            s.push_str(&format!(
                " Read its handoff note {doc} first; it is the agent's own note, not verified fact."
            ));
        }
        out.push(s);
    } else if let Some(n) = d.next.first() {
        out.push(format!("Start {n} next (call start_task)."));
    } else if d.progress.total > 0 && d.progress.done == d.progress.total {
        out.push("Every task is done: run converge (record_converge).".to_string());
    }
    out
}

/// `cwd` when it is inside a git repository, else None: outside a repository
/// every recorded commit would look lost.
pub fn repo_cwd(cwd: &Path) -> Option<&Path> {
    cwd.ancestors()
        .any(|d| d.join(".git").exists())
        .then_some(cwd)
}

fn step_name<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// Plain-text rendering for the CLI (spec-lineage §7.2).
pub fn render_text(b: &ResumeBrief) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    if b.open.is_empty() && b.selected.is_none() {
        let _ = writeln!(s, "No open work in {}.", b.project);
        return s;
    }
    if !b.open.is_empty() {
        let _ = writeln!(s, "Open work in {}:", b.project);
        for o in &b.open {
            let step = o.step.as_ref().map(step_name).unwrap_or_else(|| "-".into());
            let _ = writeln!(
                s,
                "  {}  [{}]  {}  step {}  {}/{} tasks  last activity {}",
                o.id,
                step_name(&o.kind),
                o.title,
                step,
                o.done,
                o.total,
                o.last_activity.as_deref().unwrap_or("-")
            );
        }
    }
    if let Some(d) = &b.selected {
        let _ = writeln!(s, "\n{} [{}]", d.id, step_name(&d.kind));
        if let Some(spec) = &d.spec {
            let _ = writeln!(
                s,
                "Spec: {} {} ({})",
                spec.feature_id, spec.title, spec.path
            );
        }
        if let Some(step) = &d.step {
            let _ = writeln!(s, "Step: {}", step_name(step));
        }
        let p = &d.progress;
        match &p.position {
            Some(pos) => {
                let _ = writeln!(
                    s,
                    "Group {}/{} · {} · {}/{} tasks",
                    pos.group_index, pos.group_count, pos.task, p.done, p.total
                );
            }
            None => {
                let _ = writeln!(s, "{}/{} tasks", p.done, p.total);
            }
        }
        for ip in &d.in_progress {
            match &ip.handoff_doc {
                Some(doc) => {
                    let _ = writeln!(s, "In progress: {} (handoff note: {doc})", ip.task);
                }
                None => {
                    let _ = writeln!(s, "In progress: {}", ip.task);
                }
            }
        }
        if !d.next.is_empty() {
            let _ = writeln!(s, "Next: {}", d.next.join(", "));
        }
        for t in &d.last_done {
            let _ = writeln!(s, "Done: {} at {} ({})", t.task, t.at, step_name(&t.level));
        }
        if !d.open_fixes.is_empty() {
            let _ = writeln!(s, "Open fix plans: {}", d.open_fixes.join(", "));
        }
        let tc = &d.truth_check;
        let _ = writeln!(s, "Truth check:");
        if !tc.claimed_done.is_empty() {
            let _ = writeln!(s, "  done but only claimed: {}", tc.claimed_done.join(", "));
        }
        for c in &tc.lost_commits {
            let _ = writeln!(s, "  lost commit: {} ({})", c.sha, c.task);
        }
        let o = &tc.open_requirements;
        let _ = writeln!(
            s,
            "  open requirements: {} uncovered, {} planned, {} claimed, {} implemented",
            o.uncovered, o.planned, o.claimed, o.implemented
        );
        if tc.spec_changed {
            let n = d.spec.as_ref().map_or(0, |sp| sp.changes_since.len());
            let _ = writeln!(
                s,
                "  spec changed since the last completion ({n} change(s))"
            );
        }
    }
    if !b.instructions.is_empty() {
        let _ = writeln!(s, "Instructions:");
        for (i, line) in b.instructions.iter().enumerate() {
            let _ = writeln!(s, "  {}. {line}", i + 1);
        }
    }
    s
}
