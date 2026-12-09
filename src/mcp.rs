//! `plan-atlas mcp`: an MCP server over stdio that lets Claude Code author
//! plans and track task status.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ErrorData, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_yaml_ng::{Mapping, Value};
use time::{OffsetDateTime, UtcOffset};

use crate::config::Paths;
use crate::evidence::ops::{
    EvidenceInput, complete_task_op, note_status_changes, unlink_done_tasks,
};
use crate::evidence::{TaskLevel, Via};
use crate::feature::Feature;
use crate::feature::coverage::ReqState;
use crate::feature::model::{FeatureKind, OptStep, Step};
use crate::feature::ops::{
    activate_spec, create_feature_op, get_constitution_op, record_converge_op, safe_feature_dir,
    set_track_op, update_constitution_op, update_spec_op, write_checklist_op, write_doc_op,
};
use crate::index::index_file;
use crate::lineage::{apply_fix_opened, parse_req_ref, validate_fixes};
use crate::ops::{OpError, known_plan_ids, lock_dir, safe_plan_path, set_task_status_op, valid_id};
use crate::plan::{
    Plan, TaskStatus, Warning, next_plan_id, parse_plan, plan_file_name, write_atomic,
};
use crate::project::{project_root_name, sanitize_project};
use crate::store::{PlanFilter, Store};
use crate::taxonomy::Taxonomy;

const SEARCH_LIMIT: usize = 20;
const UNTITLED: &str = "Untitled plan";
const PLAN_FILE: &str = "plan.md";

const INSTRUCTIONS: &str = "Plan Atlas stores implementation plans as Markdown files and tracks \
their tasks. Before writing a plan, call get_taxonomy (tags must come from it) and search_plans \
(to find related plans for the `related` field). Create plans with create_plan, revise them with \
update_plan, and call start_task / complete_task when you begin and finish a task.\n\n\
Every new plan starts from a spec, by one of three paths. New user-visible behavior or \
multi-step work: a feature (create_feature, then create_plan with feature_id). Fixing behavior \
that departs from a requirement already in a spec: a fix plan (create_plan with fixes, e.g. \
[\"FEAT-shop-003/FR-002\"]). Anything else (a bug where no requirement exists, config, \
dependency bumps, cleanup): a small spec (create_feature with kind \"small\"). Search \
list_features / search_plans for a matching requirement first, propose the path to the user and \
get their yes before creating anything. The spec, checklists and design docs live in Plan Atlas, \
never in the repository.\n\n\
When the user asks to continue or resume, or a session starts in a project with open work, call \
resume first and follow its instructions.";

const CREATE_PLAN_DESC: &str = "Create a new plan file and index it. Returns {plan_id, path, \
warnings}. Before calling: call get_taxonomy (every tag must be one of its tags) and \
search_plans (list related plans in `related`).\n\n\
Required structure:\n\
1. YAML frontmatter between `---` lines with `title`, `tags` (list of taxonomy tags) and \
optionally `related` (list of `{to: <plan id>, type: depends_on|extends|relates_to}`). \
`id`, `project` and `created` are assigned by the server and overwritten if present.\n\
2. Sections as `## ` headings, in order: `## 01. Overview`, `## 02. Requirements & Scope`, \
`## 03. Technical Analysis`, `## 04. Task Breakdown`, `## 05. Risks & Rollback`.\n\
3. Under section 04, one `### TASK-NNN: <name>` heading per task (TASK-001, TASK-002, ...), \
immediately followed by metadata lines: `- complexity: 1-5`, optionally `- model: \
haiku|sonnet|opus` and `- effort: low|medium|high`, `- depends_on: [TASK-001]`, \
`- status: todo`, `- tags: [<taxonomy tag>]`; then a free Markdown description.\n\n\
The plan is never rejected for structure problems: fix anything reported in `warnings` with \
update_plan. `project` defaults to the current git repository's directory name.\n\n\
Every plan links to a spec: give exactly one of `feature_id` or `fixes`. A call with neither \
is refused.\n\
- `feature_id` (e.g. FEAT-my-project-003): the plan is written as that feature's single plan.md \
(project comes from the feature) and the feature's spec becomes active. It fails if the feature \
already has a plan: use update_plan afterwards.\n\
- `fixes` (e.g. [\"FEAT-my-project-003/FR-002\"]): a fix plan for requirements of ONE existing \
feature of the same project. It is written as a flat plan with a server-managed `fixes` \
frontmatter key; every task of it counts as covering every fixed requirement. Opening it revokes \
the user's confirmation of those requirements and moves a converged feature back to active; the \
requirements stay `planned` until the fix is done. When done, call record_converge for that \
feature.\n\
- Work that matches no requirement: create_feature with kind \"small\" instead (it creates the \
plan for you).";

const UPDATE_PLAN_DESC: &str = "Replace the full Markdown of an existing plan (same structure \
as create_plan) and reindex it. The plan keeps its id, project, created date, feature and \
fixes; those frontmatter keys are overwritten. Returns {plan_id, path, warnings}; fix any warnings with \
another update_plan call.";

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListPlansArgs {
    /// Only plans of this project (directory name under plans/). Omit for all projects.
    pub project: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchPlansArgs {
    /// Full-text query over plan titles, sections, tasks and tag labels.
    pub query: String,
    /// Keep only plans (and tasks) carrying all of these taxonomy tags.
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PlanIdArgs {
    /// Plan id, e.g. PLAN-my-project-001.
    pub plan_id: String,
}

/// How much `get_plan` returns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PlanView {
    /// Everything, as before the view existed (the default).
    #[default]
    Full,
    /// The same plan without the task text it carries twice: the `### TASK-NNN`
    /// sections under `04. Task Breakdown` keep their headings, and each task's
    /// body stays in `tasks[].body_md`.
    Compact,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetPlanArgs {
    /// Plan id, e.g. PLAN-my-project-001.
    pub plan_id: String,
    /// "full" (default) or "compact": without the duplicated task sections.
    pub view: Option<PlanView>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreatePlanArgs {
    /// The full plan Markdown, including YAML frontmatter.
    pub markdown: String,
    /// Project name; defaults to the current git repository's directory name.
    pub project: Option<String>,
    /// Feature id (e.g. FEAT-my-project-003): write the plan as the feature's
    /// plan.md instead of a new file in the project. Fails if the feature
    /// already has a plan (use update_plan).
    pub feature_id: Option<String>,
    /// Requirement references this plan fixes, e.g. ["FEAT-shop-003/FR-002"]. All of one feature.
    pub fixes: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdatePlanArgs {
    /// Plan id, e.g. PLAN-my-project-001.
    pub plan_id: String,
    /// The full new plan Markdown, including YAML frontmatter.
    pub markdown: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TaskArgs {
    /// Plan id, e.g. PLAN-my-project-001.
    pub plan_id: String,
    /// Task id within the plan, e.g. TASK-001.
    pub task_id: String,
    /// "full" (default): the updated plan. "summary": only this task (with
    /// its description) and the plan's progress.
    pub view: Option<View>,
}

/// What the agent declares when completing a task (spec §7.3).
#[derive(Debug, Deserialize, JsonSchema)]
pub struct EvidenceArgs {
    /// Commits made for this task (sha, short or full; at most 20). Plan Atlas
    /// looks them up in the git repository of the current directory.
    #[serde(default)]
    pub commits: Vec<String>,
    /// Check commands that were run for this task (tests, lint, build): each
    /// exactly as it was run, not piped (at most 10, 500 characters each).
    #[serde(default)]
    pub checks: Vec<String>,
    /// Optional note for the reader (at most 500 characters).
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CompleteTaskArgs {
    /// Plan id, e.g. PLAN-my-project-001.
    pub plan_id: String,
    /// Task id within the plan, e.g. TASK-001.
    pub task_id: String,
    /// Optional evidence that the task was done.
    pub evidence: Option<EvidenceArgs>,
    /// "full" (default): the updated plan with level and hints. "summary":
    /// the task's status, level and hints and the plan's progress.
    pub view: Option<View>,
}

#[derive(Debug, Serialize)]
struct CompleteTaskOut {
    plan: Plan,
    level: TaskLevel,
    hints: Vec<String>,
}

/// Done and total tasks of a plan.
#[derive(Debug, Serialize)]
struct Progress {
    done: usize,
    total: usize,
}

fn progress(plan: &Plan) -> Progress {
    Progress {
        done: plan
            .tasks
            .iter()
            .filter(|t| t.status == TaskStatus::Done)
            .count(),
        total: plan.tasks.len(),
    }
}

#[derive(Debug, Serialize)]
struct StartTaskSummary {
    plan_id: String,
    task: crate::plan::Task,
    progress: Progress,
}

#[derive(Debug, Serialize)]
struct CompleteTaskSummary {
    plan_id: String,
    task_id: String,
    status: TaskStatus,
    level: TaskLevel,
    hints: Vec<String>,
    progress: Progress,
}

/// `start_task` result in either view.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum StartTaskOut {
    Full(Box<Plan>),
    Summary(Box<StartTaskSummary>),
}

/// `complete_task` result in either view.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum CompleteTaskViewOut {
    Full(Box<CompleteTaskOut>),
    Summary(Box<CompleteTaskSummary>),
}

fn start_task_out(plan: Plan, task_id: &str, view: View) -> Result<StartTaskOut, OpError> {
    Ok(match view {
        View::Full => StartTaskOut::Full(Box::new(plan)),
        View::Summary => {
            let progress = progress(&plan);
            let task = plan
                .tasks
                .into_iter()
                .find(|t| t.id == task_id)
                .ok_or_else(|| OpError::NotFound(format!("task not found: {task_id}")))?;
            StartTaskOut::Summary(Box::new(StartTaskSummary {
                plan_id: plan.id,
                task,
                progress,
            }))
        }
    })
}

const COMPLETE_TASK_DESC: &str = "Mark a task as done. Call this when the task is finished; \
returns { plan, level, hints }. Optional `evidence`: `commits` made for the task, `checks` = \
each check command (tests, lint, build) exactly as you ran it with the Bash tool, not piped \
(`cargo test review`, not `cargo test | tail`), and a short `note`. Plan Atlas verifies commits \
in the git repository and matches each check against the command results its hook recorded \
since the task was started: `level` is `verified` (a declared check was seen passing), \
`implemented` (a verified commit or observed file edits) or `claimed` (nothing it could check). \
If the latest observed run of a declared check failed, the call is refused and nothing changes: \
fix the problem, run the check again, then call complete_task again (do not drop the check). \
Evidence is optional and never required to close a task. With `view: \"summary\"` it returns \
{ plan_id, task_id, status, level, hints, progress } instead of the whole plan. Prefer it.";

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateFeatureArgs {
    /// Feature title.
    pub title: String,
    /// Short kebab-case name for the folder (NNN-short-name); defaults to the title.
    pub short_name: Option<String>,
    /// The full spec Markdown (frontmatter is assigned by the server).
    pub spec_markdown: String,
    /// Optional requirements quality checklist (`- [ ] CHKnnn ...` items), written
    /// to checklists/requirements.md.
    pub requirements_checklist: Option<String>,
    /// Project name; defaults to the current git repository's directory name.
    pub project: Option<String>,
    /// "feature" (default) or "small": a small spec skips clarify, checklist
    /// and analyze and gets a one-task plan.md in the same call.
    pub kind: Option<FeatureKind>,
    /// "full" (default): the whole feature. "summary": ids, status, step,
    /// track, plan id, requirement ids, warnings, last spec change,
    /// checklist counts and document paths.
    pub view: Option<View>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ResumeArgs {
    /// Feature id or plan id to continue; omit to list the open work (the
    /// only open item is selected automatically).
    pub id: Option<String>,
    /// Project name; defaults to the current git repository's directory name.
    pub project: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateSpecArgs {
    /// Feature id, e.g. FEAT-my-project-003.
    pub feature_id: String,
    /// The full new spec Markdown.
    pub spec_markdown: String,
    /// Why the spec changes. Required once the feature has a plan (the spec is
    /// then locked and every change is logged with its reason).
    pub reason: Option<String>,
    /// "full" (default): the whole feature. "summary": ids, status, step,
    /// track, plan id, requirement ids, warnings, last spec change,
    /// checklist counts and document paths.
    pub view: Option<View>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetTrackArgs {
    /// Feature id, e.g. FEAT-my-project-003.
    pub feature_id: String,
    /// Optional steps to enable: any of "clarify", "checklist", "analyze".
    pub proposed: Vec<OptStep>,
    /// One reason for EACH of "clarify", "checklist", "analyze" (keyed by step
    /// name): why it is enabled, or why it is skipped. Replaces the stored
    /// reasons, so pass the existing ones for steps you are not re-deciding.
    #[serde(default)]
    pub reasons: BTreeMap<String, String>,
    /// true only after the user confirmed the track (default false).
    #[serde(default)]
    pub confirmed: bool,
    /// "full" (default): the whole feature. "summary": ids, status, step,
    /// track, plan id, requirement ids, warnings, last spec change,
    /// checklist counts and document paths.
    pub view: Option<View>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FeatureIdArgs {
    /// Feature id, e.g. FEAT-my-project-003.
    pub feature_id: String,
}

/// How much a reading or task tool returns (`get_feature`, `start_task`,
/// `complete_task`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum View {
    /// Everything, as before the view existed (the default).
    #[default]
    Full,
    /// Only what the agent needs next: see each tool's description.
    Summary,
}

/// How much `get_feature` returns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum FeatureView {
    /// Everything, as before the view existed (the default).
    #[default]
    Full,
    /// Outlines and counts only: no section bodies, checklist items,
    /// document contents or task bodies.
    Summary,
    /// The full feature with the plan as `get_plan` `view: "compact"` gives it.
    Compact,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetFeatureArgs {
    /// Feature id, e.g. FEAT-my-project-003.
    pub feature_id: String,
    /// "full" (default); "summary": without section bodies, checklist
    /// items, document contents or task bodies; "compact": everything, with
    /// the plan's duplicated task sections left out.
    pub view: Option<FeatureView>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ProjectArgs {
    /// Project name; defaults to the current git repository's directory name.
    pub project: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WriteDocArgs {
    /// Feature id, e.g. FEAT-my-project-003.
    pub feature_id: String,
    /// One of research.md, data-model.md, quickstart.md, analysis.md, contracts/*.md, docs/*.md.
    pub path: String,
    /// The document Markdown.
    pub markdown: String,
    /// Task this document belongs to (recorded in its frontmatter).
    pub task_id: Option<String>,
    /// Workflow step it belongs to, e.g. "implement" (recorded in its frontmatter).
    pub step: Option<Step>,
    /// "full" (default): the whole feature. "summary": ids, status, step,
    /// track, plan id, requirement ids, warnings, last spec change,
    /// checklist counts and document paths.
    pub view: Option<View>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetRequirementsArgs {
    /// Feature id, e.g. FEAT-my-project-003.
    pub feature_id: String,
    /// Requirement ids (FR-001, SC-002, ...), e.g. a task's `covers`. Omit for
    /// all; an empty list returns none.
    pub ids: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetDocArgs {
    /// Feature id, e.g. FEAT-my-project-003.
    pub feature_id: String,
    /// One of research.md, data-model.md, quickstart.md, analysis.md, contracts/*.md, docs/*.md.
    pub path: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WriteChecklistArgs {
    /// Feature id, e.g. FEAT-my-project-003.
    pub feature_id: String,
    /// Checklist domain, e.g. security, api, ui, performance, data: `[a-z0-9][a-z0-9-]*`.
    pub domain: String,
    /// Markdown with `- [ ] CHKnnn <question>` items; they are renumbered and appended.
    pub markdown: String,
    /// "full" (default): the whole feature. "summary": ids, status, step,
    /// track, plan id, requirement ids, warnings, last spec change,
    /// checklist counts and document paths.
    pub view: Option<View>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RecordConvergeArgs {
    /// Feature id, e.g. FEAT-my-project-003.
    pub feature_id: String,
    /// Number of gaps found between spec and implementation in this round.
    pub gaps: u32,
    /// "full" (default): the feature plus `unverified` and
    /// `open_requirements`. "summary": the feature id, status, step, this
    /// round, `unverified` and `open_requirements`.
    pub view: Option<View>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateConstitutionArgs {
    /// Project name; defaults to the current git repository's directory name.
    pub project: Option<String>,
    /// The full constitution Markdown.
    pub markdown: String,
}

#[derive(Debug, Serialize)]
struct FeatureOut {
    feature: crate::feature::load::Feature,
    plan: Option<Plan>,
}

#[derive(Debug, Serialize)]
struct FeatureBriefOut {
    feature: crate::feature::brief::FeatureBrief,
    plan: Option<crate::feature::brief::PlanBrief>,
}

/// `get_feature` result: `{feature, plan}` in either view.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum ViewOut {
    Full(Box<FeatureOut>),
    Summary(Box<FeatureBriefOut>),
}

fn get_feature_view(ctx: &Ctx, feature_id: &str, view: FeatureView) -> Result<ViewOut, OpError> {
    let out = get_feature(ctx, feature_id)?;
    Ok(match view {
        FeatureView::Full => ViewOut::Full(Box::new(out)),
        FeatureView::Compact => ViewOut::Full(Box::new(FeatureOut {
            plan: out.plan.map(Plan::compact),
            feature: out.feature,
        })),
        FeatureView::Summary => ViewOut::Summary(Box::new(FeatureBriefOut {
            feature: crate::feature::brief::feature_brief(&out.feature),
            plan: out.plan.as_ref().map(crate::feature::brief::plan_brief),
        })),
    })
}

#[derive(Debug, Serialize)]
struct WriteResult {
    plan_id: String,
    path: PathBuf,
    warnings: Vec<Warning>,
}

#[derive(Debug, Serialize)]
struct TaxonomyTag<'a> {
    tag: &'a str,
    group: &'a str,
    label_en: &'a str,
    desc_en: &'a str,
    label_vi: &'a str,
    desc_vi: &'a str,
}

#[derive(Debug, Serialize)]
struct TaxonomyOut<'a> {
    tags: Vec<TaxonomyTag<'a>>,
}

struct Ctx {
    store: Store,
    tax: Taxonomy,
    paths: Paths,
    default_project: String,
    offset: UtcOffset,
    /// Where declared commits are looked up (the project the session runs in).
    cwd: PathBuf,
}

impl Ctx {
    fn today(&self) -> String {
        let d = OffsetDateTime::now_utc().to_offset(self.offset).date();
        format!("{:04}-{:02}-{:02}", d.year(), u8::from(d.month()), d.day())
    }
}

#[derive(Clone)]
pub struct PlanAtlasMcp {
    ctx: Arc<Ctx>,
    tool_router: ToolRouter<Self>,
}

/// Run the MCP server on stdin/stdout until the client disconnects.
pub fn run(paths: Paths) -> anyhow::Result<()> {
    // Read the local offset while still single-threaded (`time` refuses to
    // read it once other threads exist).
    let offset = UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC);
    paths.ensure().context("creating data directories")?;
    let tax = Taxonomy::load(&paths);
    let store = Store::open(&paths.db, Arc::new(tax.clone())).context("opening database")?;
    let cwd = std::env::current_dir().context("reading current directory")?;
    let ctx = Ctx {
        store,
        tax,
        paths,
        default_project: default_project(&cwd),
        offset,
        cwd,
    };
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    rt.block_on(async {
        let service = PlanAtlasMcp::new(ctx)
            .serve(rmcp::transport::stdio())
            .await
            .context("starting MCP server")?;
        service.waiting().await.context("MCP server")?;
        anyhow::Ok(())
    })?;
    // A pending stdin read cannot be cancelled; don't wait for it.
    rt.shutdown_background();
    Ok(())
}

/// Repository directory name of `cwd` (main repository for worktrees).
fn default_project(cwd: &Path) -> String {
    project_root_name(cwd).unwrap_or_else(|| "unsorted".to_string())
}

/// Split `---\n<yaml>---\n<body>`; returns (yaml, body). Body is untouched.
pub(crate) fn split_frontmatter(md: &str) -> (Option<&str>, &str) {
    let rest = md.strip_prefix('\u{feff}').unwrap_or(md);
    let Some(rest) = rest
        .strip_prefix("---\n")
        .or_else(|| rest.strip_prefix("---\r\n"))
    else {
        return (None, md);
    };
    let mut pos = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            return (Some(&rest[..pos]), &rest[pos + line.len()..]);
        }
        pos += line.len();
    }
    (None, md)
}

fn first_h1(body: &str) -> Option<String> {
    let mut in_fence = false;
    for line in body.lines() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_fence = !in_fence;
        } else if !in_fence && let Some(title) = line.strip_prefix("# ") {
            let title = title.trim();
            if !title.is_empty() {
                return Some(title.to_string());
            }
        }
    }
    None
}

/// Set `id`, `project`, `created` (and `feature` if given) in the frontmatter
/// (creating one with a `title` if absent); `fixes` is set when non-empty and
/// removed otherwise (server-managed, spec-lineage §5.1). Everything else,
/// including the body, is kept as is.
fn with_frontmatter(
    md: &str,
    id: &str,
    project: &str,
    created: &str,
    feature: Option<&str>,
    fixes: &[String],
) -> Result<String, OpError> {
    let (yaml, body) = split_frontmatter(md);
    let mut map = match yaml {
        Some(y) if y.trim().is_empty() => Mapping::new(),
        Some(y) => match serde_yaml_ng::from_str::<Value>(y) {
            Ok(Value::Mapping(m)) => m,
            Ok(Value::Null) => Mapping::new(),
            Ok(_) => {
                return Err(OpError::Invalid(
                    "frontmatter must be a YAML mapping (key: value lines)".to_string(),
                ));
            }
            Err(e) => {
                return Err(OpError::Invalid(format!(
                    "frontmatter is not valid YAML: {e}"
                )));
            }
        },
        None => Mapping::new(),
    };
    let mut set = |k: &str, v: &str| {
        map.insert(Value::String(k.to_string()), Value::String(v.to_string()));
    };
    set("id", id);
    set("project", project);
    if yaml.is_none() {
        set(
            "title",
            &first_h1(body).unwrap_or_else(|| UNTITLED.to_string()),
        );
    }
    set("created", created);
    if let Some(f) = feature {
        set("feature", f);
    }
    if fixes.is_empty() {
        map.remove("fixes");
    } else {
        map.insert(
            Value::String("fixes".to_string()),
            Value::Sequence(fixes.iter().cloned().map(Value::String).collect()),
        );
    }
    let yaml = serde_yaml_ng::to_string(&Value::Mapping(map)).map_err(OpError::internal)?;
    Ok(format!("---\n{yaml}---\n{body}"))
}

/// `<dir>/<name>.md`, or `<name>-2.md`, `-3`, ... if taken.
fn free_path(dir: &Path, file_name: &str) -> PathBuf {
    let stem = file_name.strip_suffix(".md").unwrap_or(file_name);
    let mut path = dir.join(file_name);
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem}-{n}.md"));
        n += 1;
    }
    path
}

/// Write, reindex and report the plan's warnings (parse + validate).
fn write_and_index(ctx: &Ctx, path: &Path, bytes: &[u8]) -> Result<WriteResult, OpError> {
    write_atomic(path, bytes).map_err(OpError::internal)?;
    let id = index_file(&ctx.store, &ctx.tax, &ctx.paths.plans, path)
        .map_err(OpError::internal)?
        .ok_or_else(|| OpError::internal(format!("{} vanished", path.display())))?;
    let plan = get_plan(ctx, &id)?;
    Ok(WriteResult {
        plan_id: id,
        path: path.to_path_buf(),
        warnings: plan.warnings,
    })
}

fn get_plan_view(ctx: &Ctx, plan_id: &str, view: PlanView) -> Result<Plan, OpError> {
    let plan = get_plan(ctx, plan_id)?;
    Ok(match view {
        PlanView::Full => plan,
        PlanView::Compact => plan.compact(),
    })
}

fn get_plan(ctx: &Ctx, plan_id: &str) -> Result<Plan, OpError> {
    let not_found = || OpError::NotFound(format!("plan not found: {plan_id}"));
    if !valid_id(plan_id) {
        return Err(not_found());
    }
    ctx.store
        .get_plan(plan_id)
        .map_err(OpError::internal)?
        .ok_or_else(not_found)
}

const UNLINKED_REFUSED: &str = "create_plan needs a link to a spec: every plan starts from one. \
Pick one of three paths: (1) new behavior or multi-step work: create_feature, then create_plan \
with feature_id; (2) fixing behavior that departs from an existing requirement: create_plan with \
fixes, e.g. [\"FEAT-my-project-003/FR-002\"] (find it with list_features / search_plans); \
(3) anything else (config, dependency bump, cleanup, a bug no requirement covers): create_feature \
with kind \"small\", which also creates the plan. Propose the path to the user first.";

fn create_plan(ctx: &Ctx, args: CreatePlanArgs) -> Result<WriteResult, OpError> {
    let fixes = args.fixes.unwrap_or_default();
    match (&args.feature_id, fixes.is_empty()) {
        (Some(_), false) => {
            return Err(OpError::Invalid(
                "use either feature_id (the feature's own plan) or fixes (a fix plan), not both"
                    .to_string(),
            ));
        }
        (Some(feature_id), true) => {
            return create_feature_plan(ctx, feature_id, &args.markdown);
        }
        (None, true) => return Err(OpError::Invalid(UNLINKED_REFUSED.to_string())),
        (None, false) => {}
    }
    let project = match &args.project {
        Some(p) => sanitize_project(p),
        None => ctx.default_project.clone(),
    };
    let feature = validate_fixes(&ctx.store, &project, &fixes)?;
    let reqs: Vec<String> = fixes
        .iter()
        .filter_map(|f| parse_req_ref(f))
        .map(|r| r.req)
        .collect();
    // Lock order: project dir, then the feature dir (in apply_fix_opened).
    let dir = ctx.paths.plans.join(&project);
    let _lock = lock_dir(&dir)?;
    let id = next_plan_id(&project, &known_plan_ids(&ctx.store, &project, &dir)?);
    let created = ctx.today();
    let text = with_frontmatter(&args.markdown, &id, &project, &created, None, &fixes)?;
    let title = parse_plan(text.as_bytes(), Path::new(UNTITLED)).title;
    let path = free_path(&dir, &plan_file_name(&created, &title));
    let written = write_and_index(ctx, &path, text.as_bytes())?;
    apply_fix_opened(&ctx.store, &ctx.tax, &ctx.paths, &feature.meta.id, &reqs)?;
    Ok(written)
}

/// The feature's `plan.md`: id from the project counter (project dir lock,
/// then the feature dir lock); spec status Draft → Active.
fn create_feature_plan(ctx: &Ctx, feature_id: &str, md: &str) -> Result<WriteResult, OpError> {
    let dir = safe_feature_dir(&ctx.store, &ctx.paths, feature_id)?;
    let feature = ctx
        .store
        .get_feature(feature_id)
        .map_err(OpError::internal)?
        .ok_or_else(|| OpError::NotFound(format!("feature not found: {feature_id}")))?;
    let project_dir = dir
        .parent()
        .ok_or_else(|| OpError::internal("feature dir has no parent"))?;
    let project = feature.meta.project;
    let dir_name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| OpError::internal("feature dir has no name"))?;
    let _project_lock = lock_dir(project_dir)?;
    let _lock = lock_dir(&dir)?;
    let path = dir.join(PLAN_FILE);
    if path.exists() {
        return Err(OpError::Invalid(
            "feature already has a plan; use update_plan".to_string(),
        ));
    }
    let id = next_plan_id(
        &project,
        &known_plan_ids(&ctx.store, &project, project_dir)?,
    );
    let text = with_frontmatter(md, &id, &project, &ctx.today(), Some(&dir_name), &[])?;
    activate_spec(&dir)?;
    write_and_index(ctx, &path, text.as_bytes())
}

fn update_plan(ctx: &Ctx, args: UpdatePlanArgs) -> Result<WriteResult, OpError> {
    let path = safe_plan_path(&ctx.store, &ctx.paths, &args.plan_id)?;
    let dir = path
        .parent()
        .ok_or_else(|| OpError::internal("plan path has no parent"))?;
    let _lock = lock_dir(dir)?;
    let old = get_plan(ctx, &args.plan_id)?;
    // Statuses as they are on disk now (the index may lag a hand edit).
    let old_on_disk = std::fs::read(&path)
        .map(|b| parse_plan(&b, &path))
        .unwrap_or_else(|_| old.clone());
    let created = old.created.clone().unwrap_or_else(|| ctx.today());
    let text = with_frontmatter(
        &args.markdown,
        &old.id,
        &old.project,
        &created,
        old.feature.as_deref(),
        &old.fixes,
    )?;
    let new = parse_plan(text.as_bytes(), &path);
    note_status_changes(&ctx.store, &path, &old_on_disk, &new)?;
    let written = write_and_index(ctx, &path, text.as_bytes())?;
    unlink_done_tasks(&ctx.store, &old_on_disk, &new)?;
    Ok(written)
}

fn search_plans(ctx: &Ctx, args: SearchPlansArgs) -> Result<crate::store::SearchResults, OpError> {
    let mut found = ctx
        .store
        .search(&args.query, SEARCH_LIMIT)
        .map_err(OpError::internal)?;
    if let Some(tags) = args.tags.filter(|t| !t.is_empty()) {
        let has_all = |have: &[String]| tags.iter().all(|t| have.contains(t));
        found.plans.retain(|p| has_all(&p.tags));
        // Tasks inherit their plan's topics.
        found.tasks.retain(|t| {
            let all: Vec<String> = t.task.tags.iter().chain(&t.plan_tags).cloned().collect();
            has_all(&all)
        });
        found.topics.retain(|t| tags.contains(&t.tag));
    }
    Ok(found)
}

fn get_feature(ctx: &Ctx, feature_id: &str) -> Result<FeatureOut, OpError> {
    let feature = ctx
        .store
        .get_feature(feature_id)
        .map_err(OpError::internal)?
        .ok_or_else(|| OpError::NotFound(format!("feature not found: {feature_id}")))?;
    let plan = match &feature.plan_id {
        Some(id) => ctx.store.get_plan(id).map_err(OpError::internal)?,
        None => None,
    };
    Ok(FeatureOut { feature, plan })
}

/// One requirement as `get_requirements` returns it: its current text and
/// the coverage state derived from evidence.
#[derive(Debug, Serialize)]
struct RequirementView {
    id: String,
    text: String,
    state: ReqState,
    tasks: Vec<String>,
    confirmed: bool,
    changed_at: Option<String>,
    fix_plans: Vec<String>,
}

#[derive(Debug, Serialize)]
struct RequirementsOut {
    feature_id: String,
    requirements: Vec<RequirementView>,
    /// Asked-for ids the spec does not have, in the order given.
    unknown: Vec<String>,
}

fn get_requirements(ctx: &Ctx, args: GetRequirementsArgs) -> Result<RequirementsOut, OpError> {
    let feature = ctx
        .store
        .get_feature(&args.feature_id)
        .map_err(OpError::internal)?
        .ok_or_else(|| OpError::NotFound(format!("feature not found: {}", args.feature_id)))?;
    // None = every requirement; Some([]) = none (a task that covers nothing).
    let wanted = args.ids;
    let coverage = &feature.derived.coverage.requirements;
    let requirements = feature
        .spec
        .requirements
        .iter()
        .filter(|r| wanted.as_ref().is_none_or(|ids| ids.contains(&r.id)))
        .map(|r| {
            let cov = coverage.iter().find(|c| c.id == r.id);
            RequirementView {
                id: r.id.clone(),
                text: r.text.clone(),
                state: cov.map_or(ReqState::Uncovered, |c| c.state),
                tasks: cov.map(|c| c.tasks.clone()).unwrap_or_default(),
                confirmed: cov.is_some_and(|c| c.confirmed),
                changed_at: cov.and_then(|c| c.changed_at.clone()),
                fix_plans: cov.map(|c| c.fix_plans.clone()).unwrap_or_default(),
            }
        })
        .collect();
    let unknown = wanted
        .unwrap_or_default()
        .into_iter()
        .filter(|id| !feature.spec.requirements.iter().any(|r| &r.id == id))
        .collect();
    Ok(RequirementsOut {
        feature_id: args.feature_id,
        requirements,
        unknown,
    })
}

fn project_or_default(ctx: &Ctx, project: Option<String>) -> String {
    match project {
        Some(p) => sanitize_project(&p),
        None => ctx.default_project.clone(),
    }
}

fn taxonomy(tax: &Taxonomy) -> TaxonomyOut<'_> {
    TaxonomyOut {
        tags: tax
            .tags
            .iter()
            .map(|(tag, i)| TaxonomyTag {
                tag,
                group: &i.group,
                label_en: &i.label_en,
                desc_en: &i.desc_en,
                label_vi: &i.label_vi,
                desc_vi: &i.desc_vi,
            })
            .collect(),
    }
}

#[derive(Debug, Serialize)]
struct OpenRequirement {
    id: String,
    state: ReqState,
    tasks: Vec<String>,
    /// What to do about it, in one sentence.
    next: &'static str,
}

#[derive(Debug, Serialize)]
struct ConvergeOut {
    #[serde(flatten)]
    feature: Feature,
    unverified: u32,
    open_requirements: Vec<OpenRequirement>,
}

fn next_step(state: ReqState) -> &'static str {
    match state {
        ReqState::Uncovered => "No task covers it: add a task that covers it with update_plan.",
        ReqState::Planned => "Finish the tasks that cover it, then complete them with evidence.",
        ReqState::Claimed | ReqState::Implemented => {
            "Reopen the covering task with start_task, run a check that exercises it, then \
             complete the task again with that check as evidence; or ask the user to confirm it \
             on the Coverage tab."
        }
        ReqState::Verified => "",
    }
}

/// A write tool's result in either view.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum WriteOut {
    Full(Box<Feature>),
    Summary(Box<crate::feature::brief::WriteSummary>),
}

fn write_view(feature: Feature, view: Option<View>) -> WriteOut {
    match view.unwrap_or_default() {
        View::Full => WriteOut::Full(Box::new(feature)),
        View::Summary => {
            WriteOut::Summary(Box::new(crate::feature::brief::write_summary(&feature)))
        }
    }
}

/// `record_converge` with `view: "summary"`: the round just recorded and
/// what is still open, without the feature itself.
#[derive(Debug, Serialize)]
struct ConvergeSummaryOut {
    feature_id: String,
    status: crate::feature::model::FeatureStatus,
    step: Option<Step>,
    round: Option<crate::feature::model::ConvergeRound>,
    unverified: u32,
    open_requirements: Vec<OpenRequirement>,
}

/// `record_converge` result in either view.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum ConvergeViewOut {
    Full(Box<ConvergeOut>),
    Summary(ConvergeSummaryOut),
}

fn converge_view(feature: Feature, view: View) -> ConvergeViewOut {
    let out = converge_out(feature);
    match view {
        View::Full => ConvergeViewOut::Full(Box::new(out)),
        View::Summary => ConvergeViewOut::Summary(ConvergeSummaryOut {
            feature_id: out.feature.meta.id.clone(),
            status: out.feature.meta.status,
            step: out.feature.derived.current,
            round: out.feature.meta.converge.last().cloned(),
            unverified: out.unverified,
            open_requirements: out.open_requirements,
        }),
    }
}

/// `record_converge` result: the feature plus every requirement not verified.
fn converge_out(feature: Feature) -> ConvergeOut {
    let cov = &feature.derived.coverage;
    let open_requirements = cov
        .requirements
        .iter()
        .filter(|r| r.state != ReqState::Verified)
        .map(|r| OpenRequirement {
            id: r.id.clone(),
            state: r.state,
            tasks: r.tasks.clone(),
            next: next_step(r.state),
        })
        .collect();
    ConvergeOut {
        unverified: cov.unverified(),
        open_requirements,
        feature,
    }
}

fn to_result<T: Serialize>(r: Result<T, OpError>) -> CallToolResult {
    let text = r.and_then(|v| serde_json::to_string(&v).map_err(OpError::internal));
    match text {
        Ok(json) => CallToolResult::success(vec![ContentBlock::text(json)]),
        Err(e) => {
            if let OpError::Internal(m) = &e {
                eprintln!("plan-atlas: mcp: {m}");
            }
            CallToolResult::error(vec![ContentBlock::text(e.to_string())])
        }
    }
}

#[tool_router]
impl PlanAtlasMcp {
    fn new(ctx: Ctx) -> Self {
        PlanAtlasMcp {
            ctx: Arc::new(ctx),
            tool_router: Self::tool_router(),
        }
    }

    /// Run a store operation on the blocking pool and wrap it as a tool result.
    async fn blocking<T, F>(&self, f: F) -> Result<CallToolResult, ErrorData>
    where
        T: Serialize + Send + 'static,
        F: FnOnce(&Ctx) -> Result<T, OpError> + Send + 'static,
    {
        let ctx = self.ctx.clone();
        let r = tokio::task::spawn_blocking(move || f(&ctx))
            .await
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        Ok(to_result(r))
    }

    #[tool(
        description = "List indexed plans (id, project, title, tags, created, task and done \
counts, warning count), optionally for one project.",
        annotations(read_only_hint = true)
    )]
    async fn list_plans(
        &self,
        Parameters(args): Parameters<ListPlansArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| {
            let f = PlanFilter {
                project: args.project,
                tag: None,
                standalone: false,
            };
            ctx.store.list_plans(&f).map_err(OpError::internal)
        })
        .await
    }

    #[tool(
        description = "Full-text search over all plans and tasks (accent-insensitive). Returns \
{plans, tasks, topics, features}. Call this before create_plan to find plans to list under `related`. \
`tags` keeps only results carrying all the given taxonomy tags.",
        annotations(read_only_hint = true)
    )]
    async fn search_plans(
        &self,
        Parameters(args): Parameters<SearchPlansArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| search_plans(ctx, args)).await
    }

    #[tool(
        description = "Get one plan in full: frontmatter fields, sections, tasks (id, name, \
complexity, model, effort, depends_on, status, tags, body) and structure warnings. \
`view: \"compact\"` leaves out the bodies of the `### TASK-NNN` sections, which repeat \
`tasks[].body_md`: prefer it.",
        annotations(read_only_hint = true)
    )]
    async fn get_plan(
        &self,
        Parameters(args): Parameters<GetPlanArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| get_plan_view(ctx, &args.plan_id, args.view.unwrap_or_default()))
            .await
    }

    #[tool(
        description = "List the allowed tags, each with its group and English/Vietnamese label \
and description. Plan and task tags must come from this list; call it before create_plan.",
        annotations(read_only_hint = true)
    )]
    async fn get_taxonomy(&self) -> Result<CallToolResult, ErrorData> {
        Ok(to_result(Ok(taxonomy(&self.ctx.tax))))
    }

    #[tool(description = CREATE_PLAN_DESC)]
    async fn create_plan(
        &self,
        Parameters(args): Parameters<CreatePlanArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| create_plan(ctx, args)).await
    }

    #[tool(description = UPDATE_PLAN_DESC)]
    async fn update_plan(
        &self,
        Parameters(args): Parameters<UpdatePlanArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| update_plan(ctx, args)).await
    }

    #[tool(
        description = "Create a feature (spec-driven workflow) for work that changes \
user-visible behavior or has two or more steps. Small work (a dependency bump, config, cleanup) \
passes kind \"small\": a short spec (a problem paragraph, 1-3 `- **FR-001**: ...` requirements \
under `## Requirements`, and a `## Out of scope` section); the server writes it active and \
confirmed, skips clarify / checklist / analyze, and creates plan.md with one task covering every \
requirement, so the result's plan_id is ready for start_task. A bug in an existing feature's \
requirement uses create_plan with `fixes` instead. Allocates the next NNN number, creates the feature \
folder and writes spec.md (frontmatter is assigned by the server). Write the spec for the WHAT \
and WHY, not the how; mark unknowns with [NEEDS CLARIFICATION]. `requirements_checklist` \
optionally writes checklists/requirements.md. Returns the feature (meta.id is the feature_id). \
Next: call set_track to propose the optional steps. `view: \"summary\"` returns {feature_id, status, step, track, plan_id, requirement ids, warnings, last_change, checklist counts, doc paths} instead of the whole feature: prefer it."
    )]
    async fn create_feature(
        &self,
        Parameters(args): Parameters<CreateFeatureArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| {
            let project = project_or_default(ctx, args.project);
            create_feature_op(
                &ctx.store,
                &ctx.tax,
                &ctx.paths,
                &project,
                &args.title,
                args.short_name.as_deref(),
                &args.spec_markdown,
                args.requirements_checklist.as_deref(),
                args.kind.unwrap_or_default(),
                &ctx.today(),
            )
            .map(|f| write_view(f, args.view))
        })
        .await
    }

    #[tool(
        description = "Replace the spec Markdown of a feature. The server-managed frontmatter \
(id, track, converge, changes) is kept. A converged feature whose spec body changed becomes \
active again. Once the feature has a plan, the spec is locked: `reason` is required, and the \
change is logged in the spec's `changes` (time, reason, requirement ids added / removed / \
changed). A changed or removed requirement loses the user's confirmation, and evidence recorded \
before the change no longer counts for it. `view: \"summary\"` returns {feature_id, status, step, track, plan_id, requirement ids, warnings, last_change, checklist counts, doc paths} instead of the whole feature: prefer it."
    )]
    async fn update_spec(
        &self,
        Parameters(args): Parameters<UpdateSpecArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| {
            update_spec_op(
                &ctx.store,
                &ctx.tax,
                &ctx.paths,
                &args.feature_id,
                &args.spec_markdown,
                args.reason.as_deref(),
            )
            .map(|f| write_view(f, args.view))
        })
        .await
    }

    #[tool(
        description = "Write the feature's track: which optional steps are enabled, with a \
reason each. Enable clarify when the spec still has [NEEDS CLARIFICATION] or vague scope; \
checklist when it touches security, API, UI, performance or data (one checklist per domain); \
analyze when there are 2+ user stories, more than ~15 tasks, or the project has a constitution. \
Call it right after the spec with confirmed=false, then ask the user; call it again with \
confirmed=true once they agree. Do not start the plan step until the track is confirmed. \
Re-proposing (e.g. enabling analyze after the tasks step) resets confirmed to false. `view: \"summary\"` returns {feature_id, status, step, track, plan_id, requirement ids, warnings, last_change, checklist counts, doc paths} instead of the whole feature: prefer it."
    )]
    async fn set_track(
        &self,
        Parameters(args): Parameters<SetTrackArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| {
            set_track_op(
                &ctx.store,
                &ctx.tax,
                &ctx.paths,
                &args.feature_id,
                args.proposed,
                args.reasons,
                args.confirmed,
                &ctx.today(),
            )
            .map(|f| write_view(f, args.view))
        })
        .await
    }

    #[tool(
        description = "Get one feature in full: parsed spec, track, per-step state and the \
current step (derived), checklists (items and ticked state), docs, and the linked plan. \
Returns {feature, plan} (plan is null until create_plan with feature_id). Before implementing, \
check that every checklist is fully ticked; if not, stop and ask the user whether to continue. \
`view: \"summary\"` returns the same shape without section bodies, checklist items, document \
contents or task bodies (outlines and counts only): prefer it, and read the text you need with \
get_requirements, get_doc or get_plan. `view: \"compact\"` returns the full feature with the \
plan as get_plan `view: \"compact\"` gives it: use it when you need every text.",
        annotations(read_only_hint = true)
    )]
    async fn get_feature(
        &self,
        Parameters(args): Parameters<GetFeatureArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| {
            get_feature_view(ctx, &args.feature_id, args.view.unwrap_or_default())
        })
        .await
    }

    #[tool(
        description = "Where the work stands and what to do next, derived from the spec, plan, \
docs and evidence on disk (not from memory). Call it FIRST when the user asks to continue / \
resume, or when a session starts in a project with open work and the request does not say \
which. Without `id` it lists the open work (fix plans, features and small specs not converged), \
most recent first; with one open item, or with `id` (feature id or plan id), it adds the detail: \
spec, step, progress by group, in-progress tasks (with the handoff note path, the agent's own \
note), the last done tasks, the next ready tasks, and a truth check (done tasks that are only \
claimed, recorded commits gone from the repository, open requirements, spec changes since the \
last completion). Follow its `instructions` in order; with several open items, ask the user.",
        annotations(read_only_hint = true)
    )]
    async fn resume(
        &self,
        Parameters(args): Parameters<ResumeArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| {
            let project = project_or_default(ctx, args.project);
            crate::resume::build_resume(
                &ctx.store,
                &ctx.paths,
                &project,
                args.id.as_deref(),
                crate::resume::repo_cwd(&ctx.cwd),
            )
        })
        .await
    }

    #[tool(
        description = "List features (id, project, title, status, current step, task and done \
counts, whether a checklist is pending), optionally for one project.",
        annotations(read_only_hint = true)
    )]
    async fn list_features(
        &self,
        Parameters(args): Parameters<ListPlansArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| {
            ctx.store
                .list_features(args.project.as_deref())
                .map_err(OpError::internal)
        })
        .await
    }

    #[tool(
        description = "Write a design or task document into the feature folder. `path` must be \
one of research.md, data-model.md, quickstart.md, analysis.md, contracts/*.md, docs/*.md (no \
`..`, no absolute paths). `task_id` and `step` are recorded in the document's frontmatter. \
analysis.md also records the hash of the current task set, so it is flagged stale when tasks \
change. Overwrites an existing file. `view: \"summary\"` returns {feature_id, status, step, track, plan_id, requirement ids, warnings, last_change, checklist counts, doc paths} instead of the whole feature: prefer it."
    )]
    async fn write_doc(
        &self,
        Parameters(args): Parameters<WriteDocArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| {
            write_doc_op(
                &ctx.store,
                &ctx.tax,
                &ctx.paths,
                &args.feature_id,
                &args.path,
                &args.markdown,
                args.task_id.as_deref(),
                args.step,
            )
            .map(|f| write_view(f, args.view))
        })
        .await
    }

    #[tool(
        description = "The exact current text and coverage state of some requirements of a \
feature: pass `ids` (FR-/SC- ids, e.g. a task's covers; an empty list returns none) or omit \
it for all. Returns \
{feature_id, requirements: [{id, text, state, tasks, confirmed, changed_at, fix_plans}], \
unknown}; ids the spec does not have are listed in `unknown`. Call it before each task \
instead of get_feature.",
        annotations(read_only_hint = true)
    )]
    async fn get_requirements(
        &self,
        Parameters(args): Parameters<GetRequirementsArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| get_requirements(ctx, args)).await
    }

    #[tool(
        description = "Read one design or task document of a feature (the paths write_doc \
accepts: research.md, data-model.md, quickstart.md, analysis.md, contracts/*.md, docs/*.md). \
Returns {path, title, task, step, markdown}; markdown is the body without frontmatter. Use it \
with get_feature view \"summary\", which lists the documents without their contents. A \
listed document at any other path (one written by hand) is readable only through the full \
get_feature.",
        annotations(read_only_hint = true)
    )]
    async fn get_doc(
        &self,
        Parameters(args): Parameters<GetDocArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| {
            crate::feature::ops::get_doc_op(&ctx.store, &ctx.paths, &args.feature_id, &args.path)
        })
        .await
    }

    #[tool(
        description = "Create checklists/<domain>.md or append items to it (one checklist per \
domain: security, api, ui, ...). Items are \"unit tests for requirements writing\": each asks \
whether a requirement is complete, clear, consistent and measurable (e.g. \"Is the error \
state specified for X?\"), never whether the code works. Write them as `- [ ] CHKnnn <question>`; \
all items are generated unchecked and renumbered to continue after existing ones. Existing \
items are never removed or ticked; the user ticks them in the web app. `view: \"summary\"` returns {feature_id, status, step, track, plan_id, requirement ids, warnings, last_change, checklist counts, doc paths} instead of the whole feature: prefer it."
    )]
    async fn write_checklist(
        &self,
        Parameters(args): Parameters<WriteChecklistArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| {
            write_checklist_op(
                &ctx.store,
                &ctx.tax,
                &ctx.paths,
                &args.feature_id,
                &args.domain,
                &args.markdown,
            )
            .map(|f| write_view(f, args.view))
        })
        .await
    }

    #[tool(
        description = "Record a converge round (comparing the finished work against the spec): \
`gaps` is the number of gaps found. Plan Atlas also counts the requirements that are not \
`verified` by evidence (`unverified`). The feature becomes converged only when gaps=0 and \
unverified=0; otherwise it stays active (create tasks for the gaps with update_plan). Returns the \
feature plus `unverified` and `open_requirements` ({id, state, tasks, next}): each requirement \
not verified, with what to do next. `view: \"summary\"` returns only {feature_id, status, step, \
round, unverified, open_requirements}: prefer it. Only run a gaps=0 round once every task is done; \
after the user confirms requirements on the Coverage tab, call record_converge again."
    )]
    async fn record_converge(
        &self,
        Parameters(args): Parameters<RecordConvergeArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| {
            record_converge_op(
                &ctx.store,
                &ctx.tax,
                &ctx.paths,
                &args.feature_id,
                args.gaps,
                &ctx.today(),
            )
            .map(|f| converge_view(f, args.view.unwrap_or_default()))
        })
        .await
    }

    #[tool(
        description = "Read the project's constitution.md (project-wide principles). Returns \
the Markdown, or null if the project has none. `project` defaults to the current repository.",
        annotations(read_only_hint = true)
    )]
    async fn get_constitution(
        &self,
        Parameters(args): Parameters<ProjectArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| {
            let project = project_or_default(ctx, args.project);
            get_constitution_op(&ctx.paths, &project)
        })
        .await
    }

    #[tool(
        description = "Write the project's constitution.md (replaces the whole file). Optional, \
once per project; a project with a constitution should enable the analyze step."
    )]
    async fn update_constitution(
        &self,
        Parameters(args): Parameters<UpdateConstitutionArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| {
            let project = project_or_default(ctx, args.project);
            update_constitution_op(&ctx.store, &ctx.tax, &ctx.paths, &project, &args.markdown)
        })
        .await
    }

    #[tool(
        description = "Mark a task as in_progress. Call this right before you start working on \
the task; returns the updated plan. With `view: \"summary\"` it returns only {plan_id, task, \
progress}: the task with its description, and done/total for the plan. Prefer it."
    )]
    async fn start_task(
        &self,
        Parameters(args): Parameters<TaskArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| {
            let view = args.view.unwrap_or_default();
            // The summary returns the parsed task: refuse a heading the parser
            // does not count as a task before anything is written.
            if view == View::Summary
                && !get_plan(ctx, &args.plan_id)?
                    .tasks
                    .iter()
                    .any(|t| t.id == args.task_id)
            {
                return Err(OpError::NotFound(format!(
                    "task not found: {} in {}",
                    args.task_id, args.plan_id
                )));
            }
            let plan = set_task_status_op(
                &ctx.store,
                &ctx.tax,
                &ctx.paths,
                &args.plan_id,
                &args.task_id,
                TaskStatus::InProgress,
                crate::evidence::Via::Mcp,
            )?;
            start_task_out(plan, &args.task_id, view)
        })
        .await
    }

    #[tool(description = COMPLETE_TASK_DESC)]
    async fn complete_task(
        &self,
        Parameters(args): Parameters<CompleteTaskArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.blocking(move |ctx| {
            let evidence = args.evidence.map(|e| EvidenceInput {
                commits: e.commits,
                checks: e.checks,
                note: e.note,
            });
            complete_task_op(
                &ctx.store,
                &ctx.tax,
                &ctx.paths,
                &args.plan_id,
                &args.task_id,
                evidence,
                Via::Mcp,
                Some(&ctx.cwd),
            )
            .map(|o| match args.view.unwrap_or_default() {
                View::Full => CompleteTaskViewOut::Full(Box::new(CompleteTaskOut {
                    plan: o.plan,
                    level: o.level,
                    hints: o.hints,
                })),
                View::Summary => CompleteTaskViewOut::Summary(Box::new(CompleteTaskSummary {
                    progress: progress(&o.plan),
                    status: o
                        .plan
                        .tasks
                        .iter()
                        .find(|t| t.id == args.task_id)
                        .map_or(TaskStatus::Done, |t| t.status),
                    plan_id: o.plan.id,
                    task_id: args.task_id.clone(),
                    level: o.level,
                    hints: o.hints,
                })),
            })
        })
        .await
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for PlanAtlasMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("plan-atlas", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_sanitizing() {
        assert_eq!(sanitize_project("../x"), "x");
        assert_eq!(sanitize_project("My Repo_2"), "my-repo-2");
        assert_eq!(sanitize_project("../.."), "unsorted");
    }

    #[test]
    fn frontmatter_overwrites_only_assigned_keys() {
        let md = "---\nid: OLD\ntitle: T\nowner: a\n---\nbody\n---\n";
        let out = with_frontmatter(md, "PLAN-p-001", "p", "2026-11-27", None, &[]).unwrap();
        assert_eq!(
            out,
            "---\nid: PLAN-p-001\ntitle: T\nowner: a\nproject: p\ncreated: 2026-11-27\n---\nbody\n---\n"
        );
    }

    #[test]
    fn invalid_frontmatter_is_an_error() {
        assert!(with_frontmatter("---\n: [\n---\nx\n", "i", "p", "d", None, &[]).is_err());
    }
}
