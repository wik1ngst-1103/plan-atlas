//! Spec lineage (spec-lineage-resume §5, §6): requirement references of fix
//! plans and their effect on the feature they point at.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::config::Paths;
use crate::evidence::{Confirmation, append_confirmation, confirmations_path, read_confirmed};
use crate::feature::layout::is_feature_dir_name;
use crate::feature::ops::{read_spec, with_feature, write_spec};
use crate::feature::{Feature, FeatureStatus, Spec, local_rfc3339, parse_spec};
use crate::ops::{OpError, valid_id};
use crate::plan::{Plan, Warning};
use crate::store::{Store, now_ms};
use crate::taxonomy::Taxonomy;

const SPEC_FILE: &str = "spec.md";

/// One requirement of one feature: `FEAT-shop-003/FR-002`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReqRef {
    pub feature_id: String,
    pub req: String,
}

/// "FEAT-shop-003/FR-002" → ReqRef. Both parts must pass `ops::valid_id`.
pub fn parse_req_ref(s: &str) -> Option<ReqRef> {
    let (feature_id, req) = s.trim().split_once('/')?;
    (valid_id(feature_id) && valid_id(req)).then(|| ReqRef {
        feature_id: feature_id.to_string(),
        req: req.to_string(),
    })
}

/// The single feature a plan's `fixes` point at; None when empty, unparsable or mixed.
pub fn fixes_target(fixes: &[String]) -> Option<String> {
    let mut target: Option<String> = None;
    for f in fixes {
        let r = parse_req_ref(f)?;
        match &target {
            Some(t) if *t != r.feature_id => return None,
            Some(_) => {}
            None => target = Some(r.feature_id),
        }
    }
    target
}

/// The folder of feature `feature_id` inside `project_dir`, read from the
/// files (the index may not have it yet), with its parsed spec.
pub fn find_feature_on_disk(project_dir: &Path, feature_id: &str) -> Option<(PathBuf, Spec)> {
    let number = feature_id.rsplit('-').next()?.parse::<u32>().ok()?;
    let rd = std::fs::read_dir(project_dir).ok()?;
    let mut dirs: Vec<PathBuf> = rd
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            is_feature_dir_name(&name) && name[..3].parse::<u32>().ok() == Some(number)
        })
        .map(|e| e.path())
        .collect();
    dirs.sort();
    dirs.into_iter().find_map(|dir| {
        let bytes = std::fs::read(dir.join(SPEC_FILE)).ok()?;
        let spec = parse_spec(&bytes, &dir);
        (spec.meta.id == feature_id).then_some((dir, spec))
    })
}

/// `invalid_fixes` warnings for a flat plan whose `fixes` are unparsable,
/// mixed, or name a feature (of the plan's project) or requirement that does
/// not exist. `root` is the plans root. The plan stays a normal plan.
pub fn check_fixes(root: &Path, plan: &Plan) -> Vec<Warning> {
    if plan.fixes.is_empty() {
        return Vec::new();
    }
    let warn = |m: String| vec![Warning::new("invalid_fixes", m)];
    if let Some(bad) = plan.fixes.iter().find(|f| parse_req_ref(f).is_none()) {
        return warn(format!(
            "fixes entry {bad:?} is not a requirement reference like FEAT-shop-003/FR-002"
        ));
    }
    let Some(target) = fixes_target(&plan.fixes) else {
        return warn("fixes must all point at requirements of one feature".to_string());
    };
    let project_dir = root.join(&plan.project);
    let Some((_, spec)) = find_feature_on_disk(&project_dir, &target) else {
        return warn(format!(
            "fixes points at {target}, which is not a feature of project {}",
            plan.project
        ));
    };
    let missing: Vec<String> = plan
        .fixes
        .iter()
        .filter_map(|f| parse_req_ref(f))
        .filter(|r| !spec.requirements.iter().any(|q| q.id == r.req))
        .map(|r| r.req)
        .collect();
    if missing.is_empty() {
        Vec::new()
    } else {
        warn(format!(
            "{target} has no requirement {}",
            missing.join(", ")
        ))
    }
}

/// Each ref exists (feature in `project`, requirement in its spec), all of
/// one feature (spec §5.1). Returns that feature.
pub fn validate_fixes(store: &Store, project: &str, fixes: &[String]) -> Result<Feature, OpError> {
    let invalid = |m: String| Err(OpError::Invalid(m));
    if let Some(bad) = fixes.iter().find(|f| parse_req_ref(f).is_none()) {
        return invalid(format!(
            "fixes entry {bad:?} is not a requirement reference like FEAT-shop-003/FR-002"
        ));
    }
    let Some(target) = fixes_target(fixes) else {
        return invalid(
            "fixes must point at requirements of a single feature (one fix plan per feature)"
                .to_string(),
        );
    };
    let Some(feature) = store.get_feature(&target).map_err(OpError::internal)? else {
        return invalid(format!("fixes: feature not found: {target}"));
    };
    if feature.meta.project != project {
        return invalid(format!(
            "fixes: {target} belongs to project {}, not {project}; a fix plan stays in its \
             feature's project",
            feature.meta.project
        ));
    }
    let missing: Vec<String> = fixes
        .iter()
        .filter_map(|f| parse_req_ref(f))
        .filter(|r| !feature.spec.requirements.iter().any(|q| q.id == r.req))
        .map(|r| r.req)
        .collect();
    if !missing.is_empty() {
        return invalid(format!(
            "fixes: {target} has no requirement {}",
            missing.join(", ")
        ));
    }
    Ok(feature)
}

/// Under the feature's lock: append `confirmed: false` for each requirement
/// that is currently confirmed, move a converged spec back to active,
/// reindex the feature (spec §5.2 steps 1–3).
pub fn apply_fix_opened(
    store: &Store,
    tax: &Taxonomy,
    paths: &Paths,
    feature_id: &str,
    reqs: &[String],
) -> Result<(), OpError> {
    with_feature(store, tax, paths, feature_id, |dir| {
        revoke_confirmations(dir, reqs)?;
        let (text, spec) = read_spec(dir)?;
        if spec.meta.status == FeatureStatus::Converged {
            let mut meta = spec.meta;
            meta.status = FeatureStatus::Active;
            write_spec(dir, &text, &meta)?;
        }
        Ok(())
    })
    .map(|_| ())
}

/// Append `confirmed: false` for each of `reqs` currently confirmed. Caller
/// holds the feature dir's lock.
pub(crate) fn revoke_confirmations(dir: &Path, reqs: &[String]) -> Result<(), OpError> {
    let path = confirmations_path(dir);
    let (confirmed, _) = read_confirmed(&path);
    let mut seen = BTreeSet::new();
    for req in reqs {
        if confirmed.contains(req) && seen.insert(req) {
            let record = Confirmation {
                requirement: req.clone(),
                confirmed: false,
                at: local_rfc3339(now_ms()),
            };
            append_confirmation(&path, &record).map_err(OpError::internal)?;
        }
    }
    Ok(())
}
