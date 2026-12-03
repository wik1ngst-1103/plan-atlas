//! Spec lineage (spec-lineage-resume §5, §6): requirement references of fix
//! plans and their effect on the feature they point at.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::config::Paths;
use crate::evidence::{Confirmation, append_confirmation, confirmations_path, read_confirmed};
use crate::feature::layout::is_feature_dir_name;
use crate::feature::ops::{read_spec, with_feature, write_spec};
use crate::feature::{
    Feature, FeatureStatus, Requirement, Spec, SpecChange, local_rfc3339, parse_spec,
};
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

/// By requirement id: (added, removed, changed). `changed` = same id,
/// different text after trimming whitespace (spec §6). Ids sorted.
pub fn diff_requirements(
    old: &[Requirement],
    new: &[Requirement],
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let old: BTreeMap<&str, &str> = old.iter().map(|r| (r.id.as_str(), r.text.trim())).collect();
    let new: BTreeMap<&str, &str> = new.iter().map(|r| (r.id.as_str(), r.text.trim())).collect();
    let added = new
        .keys()
        .filter(|id| !old.contains_key(*id))
        .map(|id| id.to_string())
        .collect();
    let removed = old
        .keys()
        .filter(|id| !new.contains_key(*id))
        .map(|id| id.to_string())
        .collect();
    let changed = new
        .iter()
        .filter(|(id, text)| old.get(*id).is_some_and(|o| o != *text))
        .map(|(id, _)| id.to_string())
        .collect();
    (added, removed, changed)
}

/// Latest change time per requirement id that appears in some `changed` or
/// `added` list, compared as instants (texts that do not parse lose to ones
/// that do). `added` counts too: a requirement removed and added back must not
/// inherit evidence recorded before it existed (spec-lineage §2).
pub fn requirement_changed_at(changes: &[SpecChange]) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for c in changes {
        for id in c.changed.iter().chain(&c.added) {
            let later = match out.get(id) {
                None => true,
                Some(prev) => rfc3339_nanos(&c.at) > rfc3339_nanos(prev),
            };
            if later {
                out.insert(id.clone(), c.at.clone());
            }
        }
    }
    out
}

/// `YYYY-MM-DDTHH:MM:SS[.fff][Z|±HH:MM]` as Unix nanoseconds; None when it
/// does not parse.
pub fn rfc3339_nanos(s: &str) -> Option<i128> {
    let s = s.trim();
    let num = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    if s.len() < 20 || s.as_bytes()[4] != b'-' || s.as_bytes()[10] != b'T' {
        return None;
    }
    let date = time::Date::from_calendar_date(
        num(0, 4)? as i32,
        time::Month::try_from(num(5, 7)? as u8).ok()?,
        num(8, 10)? as u8,
    )
    .ok()?;
    let (h, m, sec) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    let mut rest = &s[19..];
    let mut frac: i128 = 0;
    if let Some(r) = rest.strip_prefix('.') {
        let digits: String = r.chars().take_while(char::is_ascii_digit).collect();
        rest = &r[digits.len()..];
        let padded = format!("{:0<9}", &digits[..digits.len().min(9)]);
        frac = padded.parse().ok()?;
    }
    let offset_secs: i64 = match rest {
        "Z" | "z" => 0,
        _ => {
            let sign = match rest.as_bytes().first()? {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let oh: i64 = rest.get(1..3)?.parse().ok()?;
            let om: i64 = rest.get(4..6)?.parse().ok()?;
            if rest.len() != 6 || rest.as_bytes()[3] != b':' {
                return None;
            }
            sign * (oh * 3600 + om * 60)
        }
    };
    let time = time::Time::from_hms(h as u8, m as u8, sec as u8).ok()?;
    let local = time::PrimitiveDateTime::new(date, time).assume_utc();
    Some((i128::from(local.unix_timestamp() - offset_secs)) * 1_000_000_000 + frac)
}
