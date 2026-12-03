//! Spec lineage (spec-lineage-resume §5, §6): requirement references of fix
//! plans and their effect on the feature they point at.

use std::path::{Path, PathBuf};

use crate::feature::layout::is_feature_dir_name;
use crate::feature::{Spec, parse_spec};
use crate::ops::valid_id;
use crate::plan::{Plan, Warning};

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
