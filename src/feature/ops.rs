//! Write operations on feature folders, shared by the MCP server and the REST
//! API. Each one holds the feature dir's lock across read → write → reindex
//! and returns the freshly indexed feature.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_yaml_ng::{Mapping, Value};

use super::coverage::fix_plan_is_open;
use super::load::{Feature, load_feature_with};
use super::model::{
    ConvergeRound, FeatureKind, FeatureMeta, FeatureStatus, OptStep, Spec, SpecChange, Step, Track,
};
use super::parse::{parse_checklist, parse_spec};
use super::state::tasks_hash;
use super::write::{
    ChecklistError, append_checklist, feature_dir_name, next_feature_number, set_checklist_item,
    with_spec_frontmatter,
};
use crate::config::Paths;
use crate::evidence::{Confirmation, append_confirmation, confirmations_path};
use crate::index::index_feature_dir;
use crate::lineage::{diff_requirements, revoke_confirmations};
use crate::mcp::split_frontmatter;
use crate::ops::{OpError, known_plan_ids, lock_dir, valid_id};
use crate::plan::{next_plan_id, parse_plan, write_atomic};
use crate::project::sanitize_project;
use crate::store::Store;
use crate::taxonomy::Taxonomy;

const SPEC_FILE: &str = "spec.md";
const PLAN_FILE: &str = "plan.md";
const CHECKLISTS_DIR: &str = "checklists";
const ANALYSIS_DOC: &str = "analysis.md";
const CONSTITUTION_FILE: &str = "constitution.md";
/// Top-level docs `write_doc` may write.
const TOP_DOCS: [&str; 4] = [
    "research.md",
    "data-model.md",
    "quickstart.md",
    ANALYSIS_DOC,
];
/// Subdirs whose `<name>.md` files `write_doc` may write.
const DOC_DIRS: [&str; 2] = ["contracts", "docs"];

fn feature_not_found(feature_id: &str) -> OpError {
    OpError::NotFound(format!("feature not found: {feature_id}"))
}

/// `[a-z0-9][a-z0-9-]*` (checklist domains, doc names).
fn valid_name(name: &str) -> bool {
    let mut b = name.bytes();
    b.next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && b.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && name.len() <= 100
}

/// The feature's folder, only if it resolves to somewhere under `paths.plans`.
pub fn safe_feature_dir(
    store: &Store,
    paths: &Paths,
    feature_id: &str,
) -> Result<PathBuf, OpError> {
    if !valid_id(feature_id) {
        return Err(feature_not_found(feature_id));
    }
    let raw = store
        .feature_dir(feature_id)
        .map_err(OpError::internal)?
        .ok_or_else(|| feature_not_found(feature_id))?;
    let root = std::fs::canonicalize(&paths.plans).map_err(OpError::internal)?;
    let canonical = std::fs::canonicalize(&raw).map_err(|_| feature_not_found(feature_id))?;
    if canonical.starts_with(&root) && raw.join(SPEC_FILE).is_file() {
        // Keep the stored path (see `safe_plan_path`).
        Ok(raw)
    } else {
        Err(feature_not_found(feature_id))
    }
}

/// Reindex the feature folder and return it from the store.
fn reindex(store: &Store, tax: &Taxonomy, dir: &Path) -> Result<Feature, OpError> {
    let id = index_feature_dir(store, tax, dir)
        .map_err(OpError::internal)?
        .ok_or_else(|| OpError::internal(format!("{} has no spec.md", dir.display())))?;
    store
        .get_feature(&id)
        .map_err(OpError::internal)?
        .ok_or_else(|| feature_not_found(&id))
}

/// Under the feature dir's lock: run `f` on the dir, then reindex.
pub(crate) fn with_feature(
    store: &Store,
    tax: &Taxonomy,
    paths: &Paths,
    feature_id: &str,
    f: impl FnOnce(&Path) -> Result<(), OpError>,
) -> Result<Feature, OpError> {
    let dir = safe_feature_dir(store, paths, feature_id)?;
    let _lock = lock_dir(&dir)?;
    f(&dir)?;
    reindex(store, tax, &dir)
}

fn read_text(path: &Path) -> Result<String, OpError> {
    let bytes = std::fs::read(path).map_err(OpError::internal)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// The spec's text and parsed form.
pub(crate) fn read_spec(dir: &Path) -> Result<(String, Spec), OpError> {
    let text = read_text(&dir.join(SPEC_FILE))?;
    let spec = parse_spec(text.as_bytes(), dir);
    // Writing back a spec whose frontmatter failed to parse would replace
    // track/converge/status with defaults. A spec without frontmatter is fine.
    if let Some(w) = spec
        .warnings
        .iter()
        .find(|w| w.code == "invalid_frontmatter")
    {
        return Err(OpError::Invalid(format!(
            "spec.md frontmatter is invalid ({}); fix it before writing",
            w.message
        )));
    }
    Ok((text, spec))
}

/// Write `md` as spec.md with `meta` as its server-managed frontmatter.
pub(crate) fn write_spec(dir: &Path, md: &str, meta: &FeatureMeta) -> Result<(), OpError> {
    let text = with_spec_frontmatter(md, meta).map_err(OpError::Invalid)?;
    write_atomic(&dir.join(SPEC_FILE), text.as_bytes()).map_err(OpError::internal)
}

/// Set spec status Draft → Active (a plan was created). Caller holds the
/// feature dir's lock.
pub fn activate_spec(dir: &Path) -> Result<(), OpError> {
    let (text, spec) = read_spec(dir)?;
    if spec.meta.status != FeatureStatus::Draft {
        return Ok(());
    }
    let mut meta = spec.meta;
    meta.status = FeatureStatus::Active;
    write_spec(dir, &text, &meta)
}

/// Allocate the next `NNN-short-name` folder in the project, write spec.md
/// (server-managed frontmatter) and, if given, `checklists/requirements.md`.
///
/// `FeatureKind::Small` (spec-lineage §4.2): refused without an `FR-`
/// requirement; the spec is written active with a confirmed, empty track
/// (each optional step skipped as "small spec"), the requirements checklist
/// is ignored, and `plan.md` is created with one task covering every
/// requirement, in the same call.
#[allow(clippy::too_many_arguments)]
pub fn create_feature_op(
    store: &Store,
    tax: &Taxonomy,
    paths: &Paths,
    project: &str,
    title: &str,
    short_name: Option<&str>,
    spec_md: &str,
    requirements_checklist: Option<&str>,
    kind: FeatureKind,
    today: &str,
) -> Result<Feature, OpError> {
    let small = kind == FeatureKind::Small;
    let req_ids: Vec<String> = parse_spec(spec_md.as_bytes(), Path::new(""))
        .requirements
        .into_iter()
        .map(|r| r.id)
        .collect();
    if small && !req_ids.iter().any(|id| id.starts_with("FR-")) {
        return Err(OpError::Invalid(
            "a small spec needs at least one requirement written as `- **FR-001**: ...` under              `## Requirements`: it is the fixed input of the work"
                .to_string(),
        ));
    }
    let requirements_checklist = requirements_checklist.filter(|_| !small);
    let project = sanitize_project(project);
    let project_dir = paths.plans.join(&project);
    // Numbering is serialized on the project dir (lock order: project, then feature).
    let _project_lock = lock_dir(&project_dir)?;
    let short = short_name.filter(|s| !s.trim().is_empty()).unwrap_or(title);
    // A number still named by a fix plan (its folder deleted by hand) is never
    // handed out again, or the orphaned fix would attach to the new feature.
    let prefix = format!("FEAT-{project}-");
    let fixed_max = store
        .fix_plans_in_project(&project)
        .map_err(OpError::internal)?
        .iter()
        .flat_map(|p| p.fixes.iter())
        .filter_map(|r| crate::lineage::parse_req_ref(r))
        .filter_map(|r| r.feature_id.strip_prefix(&prefix)?.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    let mut n = next_feature_number(&project_dir).max(fixed_max + 1);
    // A numbered dir without spec.md is not a feature; never write into it.
    let (name, dir) = loop {
        let name = feature_dir_name(n, short);
        let dir = project_dir.join(&name);
        if !dir.exists() {
            break (name, dir);
        }
        n += 1;
    };
    let meta = FeatureMeta {
        id: format!("FEAT-{project}-{n:03}"),
        project: project.clone(),
        feature: name.clone(),
        title: title.to_string(),
        kind,
        status: if small {
            FeatureStatus::Active
        } else {
            FeatureStatus::Draft
        },
        created: Some(today.to_string()),
        track: if small {
            small_track(today)
        } else {
            Track::default()
        },
        converge: Vec::new(),
        changes: Vec::new(),
    };
    let text = with_spec_frontmatter(spec_md, &meta).map_err(OpError::Invalid)?;
    let plan_text = if small {
        let id = next_plan_id(&project, &known_plan_ids(store, &project, &project_dir)?);
        Some(small_plan(&id, &project, title, &name, today, &req_ids)?)
    } else {
        None
    };
    let _lock = lock_dir(&dir)?;
    write_atomic(&dir.join(SPEC_FILE), text.as_bytes()).map_err(OpError::internal)?;
    if let Some(plan) = plan_text {
        write_atomic(&dir.join(PLAN_FILE), plan.as_bytes()).map_err(OpError::internal)?;
    }
    if let Some(md) = requirements_checklist {
        let path = dir.join(CHECKLISTS_DIR).join("requirements.md");
        std::fs::create_dir_all(dir.join(CHECKLISTS_DIR)).map_err(OpError::internal)?;
        write_atomic(&path, append_checklist(None, md).as_bytes()).map_err(OpError::internal)?;
    }
    reindex(store, tax, &dir)
}

/// Reason recorded for each optional step a small spec skips.
const SMALL_REASON: &str = "small spec";

fn small_track(today: &str) -> Track {
    Track {
        proposed: Vec::new(),
        reasons: ["clarify", "checklist", "analyze"]
            .into_iter()
            .map(|k| (k.to_string(), SMALL_REASON.to_string()))
            .collect(),
        confirmed: true,
        confirmed_at: Some(today.to_string()),
    }
}

/// The one-task plan.md of a small spec: TASK-001 named after the spec,
/// covering every requirement in spec order; the other numbered sections
/// are present and empty so the plan passes structure validation.
fn small_plan(
    id: &str,
    project: &str,
    title: &str,
    dir_name: &str,
    today: &str,
    covers: &[String],
) -> Result<String, OpError> {
    let mut map = Mapping::new();
    for (k, v) in [
        ("id", id),
        ("project", project),
        ("title", title),
        ("feature", dir_name),
        ("created", today),
    ] {
        map.insert(Value::String(k.to_string()), Value::String(v.to_string()));
    }
    let yaml = serde_yaml_ng::to_string(&Value::Mapping(map)).map_err(OpError::internal)?;
    let name = title.replace(['\n', '\r'], " ");
    Ok(format!(
        "---\n{yaml}---\n## 01. Overview\n\n## 02. Requirements & Scope\n\n\
         ## 03. Technical Analysis\n\n## 04. Task Breakdown\n\n### TASK-001: {name}\n\
         - complexity: 2\n- status: todo\n- covers: [{}]\n\n## 05. Risks & Rollback\n",
        covers.join(", ")
    ))
}

/// Replace the spec body; keeps id/project/feature/created/track/converge/changes.
/// A converged spec whose body changed becomes active again.
///
/// Spec-lineage §6: once the feature has a plan.md the spec is locked. Then a
/// non-blank `reason` is required (nothing is written without one), the edit
/// is appended to `changes` with the requirement ids added / removed /
/// changed, and the confirmations of changed and removed requirements are
/// revoked. An unlocked spec logs nothing and needs no reason.
pub fn update_spec_op(
    store: &Store,
    tax: &Taxonomy,
    paths: &Paths,
    feature_id: &str,
    spec_md: &str,
    reason: Option<&str>,
) -> Result<Feature, OpError> {
    with_feature(store, tax, paths, feature_id, |dir| {
        let (old_text, old) = read_spec(dir)?;
        let locked = dir.join(PLAN_FILE).is_file();
        let reason = reason.map(str::trim).filter(|r| !r.is_empty());
        if locked && reason.is_none() {
            return Err(OpError::Invalid(
                "this feature already has a plan, so its spec is locked: pass a `reason`                  saying why the spec changes (it is logged with the change)"
                    .to_string(),
            ));
        }
        let mut meta = old.meta;
        let changed = split_frontmatter(&old_text).1 != split_frontmatter(spec_md).1;
        if changed && meta.status == FeatureStatus::Converged {
            meta.status = FeatureStatus::Active;
        }
        if let (true, Some(reason)) = (locked, reason) {
            let new = parse_spec(spec_md.as_bytes(), dir);
            let (added, removed, changed) = diff_requirements(&old.requirements, &new.requirements);
            let revoked: Vec<String> = changed.iter().chain(&removed).cloned().collect();
            revoke_confirmations(dir, &revoked)?;
            meta.changes.push(SpecChange {
                at: crate::feature::local_rfc3339_millis(crate::store::now_ms()),
                reason: reason.to_string(),
                added,
                removed,
                changed,
            });
        }
        write_spec(dir, spec_md, &meta)
    })
}

/// Write `track`. Confirming sets `confirmed_at` the first time only; a new
/// unconfirmed proposal keeps it.
#[allow(clippy::too_many_arguments)]
pub fn set_track_op(
    store: &Store,
    tax: &Taxonomy,
    paths: &Paths,
    feature_id: &str,
    proposed: Vec<OptStep>,
    reasons: BTreeMap<String, String>,
    confirmed: bool,
    today: &str,
) -> Result<Feature, OpError> {
    with_feature(store, tax, paths, feature_id, |dir| {
        let (text, spec) = read_spec(dir)?;
        let mut meta = spec.meta;
        let confirmed_at = match meta.track.confirmed_at.take() {
            None if confirmed => Some(today.to_string()),
            at => at,
        };
        meta.track = Track {
            proposed,
            reasons,
            confirmed,
            confirmed_at,
        };
        write_spec(dir, &text, &meta)
    })
}

/// `rel_path` if it is one of the docs `write_doc` may write.
fn check_doc_path(rel_path: &str) -> Result<(), OpError> {
    // Evidence is written by the server only (spec §4.1).
    if rel_path.split(['/', '\\']).next() == Some(crate::evidence::EVIDENCE_DIR) {
        return Err(OpError::Invalid(format!(
            "invalid doc path {rel_path:?}: evidence/ is managed by Plan Atlas"
        )));
    }
    let ok = TOP_DOCS.contains(&rel_path)
        || rel_path.split_once('/').is_some_and(|(d, f)| {
            DOC_DIRS.contains(&d) && f.strip_suffix(".md").is_some_and(valid_name)
        });
    if ok {
        Ok(())
    } else {
        Err(OpError::Invalid(format!(
            "invalid doc path {rel_path:?}: allowed are research.md, data-model.md, \
             quickstart.md, analysis.md, contracts/<name>.md, docs/<name>.md \
             (<name> = [a-z0-9][a-z0-9-]*)"
        )))
    }
}

/// Set (`Some`) or remove (`None`) keys in `md`'s frontmatter. Without any
/// frontmatter and nothing to set, `md` is returned unchanged.
fn set_frontmatter_keys(md: &str, keys: &[(&str, Option<Value>)]) -> Result<String, OpError> {
    let (yaml, body) = split_frontmatter(md);
    if yaml.is_none() && keys.iter().all(|(_, v)| v.is_none()) {
        return Ok(md.to_string());
    }
    let mut map = match yaml.map(serde_yaml_ng::from_str::<Value>) {
        None | Some(Ok(Value::Null)) => Mapping::new(),
        Some(Ok(Value::Mapping(m))) => m,
        Some(Ok(_)) => {
            return Err(OpError::Invalid(
                "frontmatter must be a YAML mapping".to_string(),
            ));
        }
        Some(Err(e)) => {
            return Err(OpError::Invalid(format!(
                "frontmatter is not valid YAML: {e}"
            )));
        }
    };
    for (k, v) in keys {
        match v {
            Some(v) => {
                map.insert(Value::String(k.to_string()), v.clone());
            }
            None => {
                map.remove(*k);
            }
        }
    }
    let yaml = serde_yaml_ng::to_string(&Value::Mapping(map)).map_err(OpError::internal)?;
    Ok(format!("---\n{yaml}---\n{body}"))
}

/// A design or task document of a feature, read back (`get_doc`).
#[derive(Debug, Serialize)]
pub struct DocOut {
    pub path: String,
    pub title: String,
    pub task: Option<String>,
    pub step: Option<Step>,
    /// The document body, without its frontmatter.
    pub markdown: String,
}

/// Read one document of a feature. `rel_path` follows the `write_doc` rules,
/// so the spec, checklists and evidence cannot be read through it.
pub fn get_doc_op(
    store: &Store,
    paths: &Paths,
    feature_id: &str,
    rel_path: &str,
) -> Result<DocOut, OpError> {
    check_doc_path(rel_path)?;
    let dir = safe_feature_dir(store, paths, feature_id)?;
    let not_found = || OpError::NotFound(format!("document not found: {rel_path}"));
    // `check_doc_path` allows no `.` or `..`, so the resolved path equals the
    // joined one unless a symlink is on the way: refuse those, as write_doc
    // does, so a link cannot lead outside the feature folder.
    let root = std::fs::canonicalize(&dir).map_err(OpError::internal)?;
    let target = match std::fs::canonicalize(dir.join(rel_path)) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(not_found()),
        Err(e) => return Err(OpError::internal(e)),
    };
    if target != root.join(rel_path) {
        return Err(OpError::Invalid(format!(
            "invalid doc path {rel_path:?}: symbolic links are not followed"
        )));
    }
    let text = std::fs::read_to_string(&target).map_err(OpError::internal)?;
    let (_, body) = crate::mcp::split_frontmatter(&text);
    let feature = store
        .get_feature(feature_id)
        .map_err(OpError::internal)?
        .ok_or_else(|| feature_not_found(feature_id))?;
    let meta = feature.docs.iter().find(|d| d.path == rel_path);
    Ok(DocOut {
        path: rel_path.to_string(),
        title: meta.map(|d| d.title.clone()).unwrap_or_default(),
        task: meta.and_then(|d| d.task.clone()),
        step: meta.and_then(|d| d.step),
        markdown: body.trim_start_matches('\n').to_string(),
    })
}

/// Write a design doc or task doc. `task`/`step` go into its frontmatter;
/// `analysis.md` also records the current plan's `tasks_hash`.
#[allow(clippy::too_many_arguments)]
pub fn write_doc_op(
    store: &Store,
    tax: &Taxonomy,
    paths: &Paths,
    feature_id: &str,
    rel_path: &str,
    md: &str,
    task_id: Option<&str>,
    step: Option<Step>,
) -> Result<Feature, OpError> {
    check_doc_path(rel_path)?;
    if let Some(t) = task_id
        && !valid_id(t)
    {
        return Err(OpError::Invalid(format!("invalid task id: {t}")));
    }
    with_feature(store, tax, paths, feature_id, |dir| {
        let mut keys: Vec<(&str, Option<Value>)> = Vec::new();
        if let Some(t) = task_id {
            keys.push(("task", Some(Value::String(t.to_string()))));
        }
        if let Some(s) = step {
            keys.push((
                "step",
                Some(serde_yaml_ng::to_value(s).map_err(OpError::internal)?),
            ));
        }
        if rel_path == ANALYSIS_DOC {
            let plan_path = dir.join(PLAN_FILE);
            let hash = if plan_path.is_file() {
                let bytes = std::fs::read(&plan_path).map_err(OpError::internal)?;
                Some(Value::String(tasks_hash(&parse_plan(&bytes, &plan_path))))
            } else {
                None
            };
            keys.push(("tasks_hash", hash));
        }
        let text = set_frontmatter_keys(md, &keys)?;
        let path = dir.join(rel_path);
        let parent = path
            .parent()
            .ok_or_else(|| OpError::internal("doc path has no parent"))?;
        std::fs::create_dir_all(parent).map_err(OpError::internal)?;
        // A symlinked `docs/` must not lead outside the feature folder.
        let inside = std::fs::canonicalize(parent)
            .and_then(|p| Ok(p.starts_with(std::fs::canonicalize(dir)?)))
            .map_err(OpError::internal)?;
        if !inside {
            return Err(OpError::Invalid(format!(
                "{rel_path} resolves outside the feature folder"
            )));
        }
        write_atomic(&path, text.as_bytes()).map_err(OpError::internal)
    })
}

fn checklist_path(dir: &Path, domain: &str) -> Result<PathBuf, OpError> {
    if !valid_name(domain) {
        return Err(OpError::Invalid(format!(
            "invalid checklist domain {domain:?} (expected [a-z0-9][a-z0-9-]*)"
        )));
    }
    Ok(dir.join(CHECKLISTS_DIR).join(format!("{domain}.md")))
}

/// Create `checklists/<domain>.md` or append `md`'s items to it (existing
/// lines untouched, CHK numbers continue).
pub fn write_checklist_op(
    store: &Store,
    tax: &Taxonomy,
    paths: &Paths,
    feature_id: &str,
    domain: &str,
    md: &str,
) -> Result<Feature, OpError> {
    if parse_checklist(append_checklist(None, md).as_bytes(), domain)
        .items
        .is_empty()
    {
        return Err(OpError::Invalid(
            "checklist has no `- [ ] CHK###` items".to_string(),
        ));
    }
    with_feature(store, tax, paths, feature_id, |dir| {
        let path = checklist_path(dir, domain)?;
        let existing = if path.is_file() {
            Some(read_text(&path)?)
        } else {
            None
        };
        let text = append_checklist(existing.as_deref(), md);
        std::fs::create_dir_all(dir.join(CHECKLISTS_DIR)).map_err(OpError::internal)?;
        write_atomic(&path, text.as_bytes()).map_err(OpError::internal)
    })
}

/// Tick or untick one `CHKnnn` item of `checklists/<domain>.md`.
pub fn set_checklist_item_op(
    store: &Store,
    tax: &Taxonomy,
    paths: &Paths,
    feature_id: &str,
    domain: &str,
    chk: &str,
    checked: bool,
) -> Result<Feature, OpError> {
    with_feature(store, tax, paths, feature_id, |dir| {
        let path = checklist_path(dir, domain)?;
        if !path.is_file() {
            return Err(OpError::NotFound(format!("checklist not found: {domain}")));
        }
        let bytes = std::fs::read(&path).map_err(OpError::internal)?;
        let new = set_checklist_item(&bytes, chk, checked).map_err(|e| match e {
            ChecklistError::ItemNotFound(_) => {
                OpError::NotFound(format!("checklist item not found: {chk} in {domain}"))
            }
        })?;
        write_atomic(&path, &new).map_err(OpError::internal)
    })
}

/// Append a converge round; `gaps == 0` → converged, otherwise active.
pub fn record_converge_op(
    store: &Store,
    tax: &Taxonomy,
    paths: &Paths,
    feature_id: &str,
    gaps: u32,
    today: &str,
) -> Result<Feature, OpError> {
    with_feature(store, tax, paths, feature_id, |dir| {
        let (text, spec) = read_spec(dir)?;
        // Requirements not verified right now, from the files (spec §6).
        let (fresh, _) =
            load_feature_with(tax, dir, |id| store.fix_plans_for(id)).map_err(OpError::internal)?;
        let unverified = fresh.derived.coverage.unverified();
        let mut meta = spec.meta;
        let round = meta.converge.last().map_or(0, |r| r.round) + 1;
        meta.converge.push(ConvergeRound {
            round,
            gaps,
            unverified,
            at: today.to_string(),
        });
        meta.status = if gaps == 0 && unverified == 0 {
            FeatureStatus::Converged
        } else {
            FeatureStatus::Active
        };
        write_spec(dir, &text, &meta)
    })
}

fn constitution_path(paths: &Paths, project: &str) -> (PathBuf, PathBuf) {
    let dir = paths.plans.join(sanitize_project(project));
    (dir.join(CONSTITUTION_FILE), dir)
}

/// The project's `constitution.md`, if any.
pub fn get_constitution_op(paths: &Paths, project: &str) -> Result<Option<String>, OpError> {
    let (path, _) = constitution_path(paths, project);
    match std::fs::read(&path) {
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(OpError::internal(e)),
    }
}

/// Write the project's `constitution.md` under the project dir's lock and
/// reindex the project's features (`has_constitution`).
pub fn update_constitution_op(
    store: &Store,
    tax: &Taxonomy,
    paths: &Paths,
    project: &str,
    md: &str,
) -> Result<(), OpError> {
    let (path, dir) = constitution_path(paths, project);
    let _lock = lock_dir(&dir)?;
    write_atomic(&path, md.as_bytes()).map_err(OpError::internal)?;
    for feature_dir in store.all_feature_dirs().map_err(OpError::internal)? {
        if feature_dir.parent() == Some(dir.as_path()) {
            index_feature_dir(store, tax, &feature_dir).map_err(OpError::internal)?;
        }
    }
    Ok(())
}

/// Record the user's confirmation (or revocation) of one requirement in the
/// feature's `evidence/confirmations.jsonl` (spec §4.1, §9.3). NotFound when
/// `req_id` is not a requirement of the spec. Status is never changed here:
/// the agent calls `record_converge` again (spec §6).
pub fn confirm_requirement_op(
    store: &Store,
    tax: &Taxonomy,
    paths: &Paths,
    feature_id: &str,
    req_id: &str,
    confirmed: bool,
) -> Result<Feature, OpError> {
    let not_found = || OpError::NotFound(format!("requirement not found: {req_id}"));
    if !valid_id(req_id) {
        return Err(not_found());
    }
    with_feature(store, tax, paths, feature_id, |dir| {
        let spec = parse_spec(read_text(&dir.join(SPEC_FILE))?.as_bytes(), dir);
        if !spec.requirements.iter().any(|r| r.id == req_id) {
            return Err(not_found());
        }
        // An open fix plan keeps the requirement `planned`; confirming it by
        // hand is refused, revoking stays allowed (spec-lineage §5.2).
        if confirmed {
            let open: Vec<String> = store
                .fix_plans_for(feature_id)
                .map_err(OpError::internal)?
                .into_iter()
                .filter(fix_plan_is_open)
                .filter(|p| {
                    p.fixes
                        .iter()
                        .filter_map(|f| crate::lineage::parse_req_ref(f))
                        .any(|r| r.req == req_id)
                })
                .map(|p| p.id)
                .collect();
            if !open.is_empty() {
                return Err(OpError::Invalid(format!(
                    "{req_id} has an open fix plan ({}); it can be confirmed once the fix is done",
                    open.join(", ")
                )));
            }
        }
        let record = Confirmation {
            requirement: req_id.to_string(),
            confirmed,
            at: crate::feature::local_rfc3339(crate::store::now_ms()),
        };
        append_confirmation(&confirmations_path(dir), &record).map_err(OpError::internal)
    })
}
