//! Append-only JSON Lines files holding evidence (spec §4.1). Callers hold
//! `ops::lock_dir` on the plan's (or feature's) directory while appending.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::model::{Completion, Confirmation};
use crate::plan::model::Warning;

pub const EVIDENCE_DIR: &str = "evidence";
const CONFIRMATIONS_FILE: &str = "confirmations.jsonl";

/// One line on disk, tagged by `type`.
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Record {
    Completion(Completion),
    Confirmation(Confirmation),
}

/// `<plan dir>/evidence/<plan_id>.jsonl`.
pub fn completions_path(plan_path: &Path, plan_id: &str) -> PathBuf {
    let dir = plan_path.parent().unwrap_or(Path::new(""));
    dir.join(EVIDENCE_DIR).join(format!("{plan_id}.jsonl"))
}

/// Plan ids that have an evidence file in a project folder: `<dir>/evidence/`
/// (plain plans) and `<dir>/<sub>/evidence/` (feature plans). Evidence outlives
/// a deleted plan, so these ids must never be handed out again.
pub fn evidence_plan_ids(project_dir: &Path) -> Vec<String> {
    let mut dirs = vec![project_dir.join(EVIDENCE_DIR)];
    if let Ok(entries) = std::fs::read_dir(project_dir) {
        dirs.extend(
            entries
                .flatten()
                .map(|e| e.path().join(EVIDENCE_DIR))
                .filter(|p| p.is_dir()),
        );
    }
    let mut ids = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == CONFIRMATIONS_FILE {
                continue;
            }
            if let Some(id) = name.strip_suffix(".jsonl") {
                ids.push(id.to_string());
            }
        }
    }
    ids
}

/// `<feature dir>/evidence/confirmations.jsonl`.
pub fn confirmations_path(feature_dir: &Path) -> PathBuf {
    feature_dir.join(EVIDENCE_DIR).join(CONFIRMATIONS_FILE)
}

fn append(path: &Path, rec: &Record) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut line = serde_json::to_string(rec).map_err(io::Error::other)?;
    line.push('\n');
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    f.write_all(line.as_bytes())?;
    f.sync_data()
}

pub fn append_completion(path: &Path, c: &Completion) -> io::Result<()> {
    append(path, &Record::Completion(c.clone()))
}

pub fn append_confirmation(path: &Path, c: &Confirmation) -> io::Result<()> {
    append(path, &Record::Confirmation(c.clone()))
}

/// Every parsable record in file order, plus one warning if any line was
/// unreadable (cut off, not JSON, unknown `type`). Missing file = empty.
fn read_records(path: &Path) -> (Vec<Record>, Vec<Warning>) {
    let text = match std::fs::read(path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (vec![], vec![]),
        Err(e) => {
            return (
                vec![],
                vec![Warning::new(
                    "invalid_evidence",
                    format!("could not read {}: {e}", path.display()),
                )],
            );
        }
    };
    let mut records = Vec::new();
    let mut bad = 0usize;
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<Record>(line) {
            Ok(r) => records.push(r),
            Err(_) => bad += 1,
        }
    }
    let warnings = if bad > 0 {
        vec![Warning::new(
            "invalid_evidence",
            format!("{bad} unreadable line(s) skipped in {}", path.display()),
        )]
    } else {
        vec![]
    };
    (records, warnings)
}

/// Latest completion per task id. Missing file = empty, no warning.
pub fn read_completions(path: &Path) -> (BTreeMap<String, Completion>, Vec<Warning>) {
    let (records, warnings) = read_records(path);
    let mut map = BTreeMap::new();
    for r in records {
        if let Record::Completion(c) = r {
            map.insert(c.task.clone(), c);
        }
    }
    (map, warnings)
}

/// Requirement ids whose latest confirmation has `confirmed: true`.
pub fn read_confirmed(path: &Path) -> (BTreeSet<String>, Vec<Warning>) {
    let (records, warnings) = read_records(path);
    let mut set = BTreeSet::new();
    for r in records {
        if let Record::Confirmation(c) = r {
            if c.confirmed {
                set.insert(c.requirement);
            } else {
                set.remove(&c.requirement);
            }
        }
    }
    (set, warnings)
}
