//! Writers for feature files: spec frontmatter, numbering, checklist edits.

use std::path::Path;

use serde_yaml_ng::{Mapping, Value};

use super::layout::is_feature_dir_name;
use super::model::{FeatureKind, FeatureMeta};
use crate::mcp::split_frontmatter;
use crate::plan::slug::slugify;
use crate::plan::write::{content, is_fence};

const SHORT_NAME_WORDS: usize = 4;

/// Replace server-managed keys (id, project, feature, kind, created, status, track, converge, changes)
/// in `md`'s frontmatter with `meta`; keep `title` from md if present; keep other keys.
pub fn with_spec_frontmatter(md: &str, meta: &FeatureMeta) -> Result<String, String> {
    let (yaml, body) = split_frontmatter(md);
    let mut map = match yaml {
        Some(y) if y.trim().is_empty() => Mapping::new(),
        Some(y) => match serde_yaml_ng::from_str::<Value>(y) {
            Ok(Value::Mapping(m)) => m,
            Ok(Value::Null) => Mapping::new(),
            Ok(_) => return Err("frontmatter must be a YAML mapping".to_string()),
            Err(e) => return Err(format!("frontmatter is not valid YAML: {e}")),
        },
        None => Mapping::new(),
    };
    let key = |k: &str| Value::String(k.to_string());
    let text = |v: &str| Value::String(v.to_string());
    let has_title = map.get("title").is_some();
    if !has_title {
        map.insert(key("title"), text(&meta.title));
    }
    map.insert(key("id"), text(&meta.id));
    map.insert(key("project"), text(&meta.project));
    map.insert(key("feature"), text(&meta.feature));
    match &meta.created {
        Some(c) => {
            map.insert(key("created"), text(c));
        }
        None => {
            map.remove("created");
        }
    }
    let to_val = |r: Result<Value, serde_yaml_ng::Error>| r.map_err(|e| e.to_string());
    match meta.kind {
        FeatureKind::Feature => {
            map.remove("kind");
        }
        kind => {
            map.insert(key("kind"), to_val(serde_yaml_ng::to_value(kind))?);
        }
    }
    map.insert(key("status"), to_val(serde_yaml_ng::to_value(meta.status))?);
    map.insert(key("track"), to_val(serde_yaml_ng::to_value(&meta.track))?);
    map.insert(
        key("converge"),
        to_val(serde_yaml_ng::to_value(&meta.converge))?,
    );
    if meta.changes.is_empty() {
        map.remove("changes");
    } else {
        map.insert(
            key("changes"),
            to_val(serde_yaml_ng::to_value(&meta.changes))?,
        );
    }
    let yaml = serde_yaml_ng::to_string(&Value::Mapping(map)).map_err(|e| e.to_string())?;
    Ok(format!("---\n{yaml}---\n{body}"))
}

/// Max NNN among feature dirs in `project_dir` + 1 (1 if none).
pub fn next_feature_number(project_dir: &Path) -> u32 {
    let Ok(rd) = std::fs::read_dir(project_dir) else {
        return 1;
    };
    rd.flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            (is_feature_dir_name(&name) && e.path().join("spec.md").is_file())
                .then(|| name[..3].parse::<u32>().ok())
                .flatten()
        })
        .max()
        .map_or(1, |n| n + 1)
}

/// "003-product-reviews" from (3, short_name or slugify(title) truncated to 4 words).
pub fn feature_dir_name(n: u32, short_name: &str) -> String {
    let slug = slugify(short_name);
    let words: Vec<&str> = slug.split('-').filter(|w| !w.is_empty()).collect();
    let short = if words.is_empty() {
        "feature".to_string()
    } else {
        words[..words.len().min(SHORT_NAME_WORDS)].join("-")
    };
    format!("{n:03}-{short}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChecklistError {
    ItemNotFound(String),
}

impl std::fmt::Display for ChecklistError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ItemNotFound(id) => write!(f, "checklist item {id} not found"),
        }
    }
}

impl std::error::Error for ChecklistError {}

/// `(box offset, id)` when `line` is `<ws>- [ |x|X] CHK\d{3} ...`; offset is the
/// byte index of the character inside the brackets.
fn chk_line(line: &[u8]) -> Option<(usize, String)> {
    let c = content(line);
    let ws = c.len() - c.trim_ascii_start().len();
    let rest = &c[ws..];
    let rest_after = rest.strip_prefix(b"- [")?;
    let mark = *rest_after.first()?;
    if !matches!(mark, b' ' | b'x' | b'X') {
        return None;
    }
    let tail = rest_after[1..].strip_prefix(b"] CHK")?;
    let digits = tail.get(..3)?;
    if !digits.iter().all(u8::is_ascii_digit) || tail.get(3) != Some(&b' ') {
        return None;
    }
    let id = format!("CHK{}", std::str::from_utf8(digits).ok()?);
    Some((ws + 3, id))
}

/// Rewrite only the `[ ]`/`[x]` of the CHK line; preserve CRLF; skip fenced blocks.
pub fn set_checklist_item(
    bytes: &[u8],
    chk: &str,
    checked: bool,
) -> Result<Vec<u8>, ChecklistError> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut in_fence = false;
    let mut found = false;
    for line in bytes.split_inclusive(|&b| b == b'\n') {
        if is_fence(line) {
            in_fence = !in_fence;
        }
        let mut line = line.to_vec();
        if !in_fence
            && !found
            && let Some((at, id)) = chk_line(&line)
            && id == chk
        {
            line[at] = if checked { b'x' } else { b' ' };
            found = true;
        }
        out.extend_from_slice(&line);
    }
    if found {
        Ok(out)
    } else {
        Err(ChecklistError::ItemNotFound(chk.to_string()))
    }
}

fn max_chk(md: &str) -> u32 {
    let mut in_fence = false;
    let mut max = 0;
    for line in md.split_inclusive('\n') {
        if is_fence(line.as_bytes()) {
            in_fence = !in_fence;
        } else if !in_fence && let Some((_, id)) = chk_line(line.as_bytes()) {
            max = max.max(id[3..].parse().unwrap_or(0));
        }
    }
    max
}

/// Append items of `new_md` (its `- [ ] CHKxxx` lines and `## ` headings) to `existing`,
/// renumbering new items to continue after the existing max CHK; existing lines untouched.
/// `existing = None` → `new_md` renumbered from CHK001.
pub fn append_checklist(existing: Option<&str>, new_md: &str) -> String {
    let mut out = existing.unwrap_or("").to_string();
    let mut next = existing.map_or(0, max_chk) + 1;
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    let mut in_fence = false;
    let mut want_title = existing.is_none_or(|e| e.trim().is_empty());
    for line in new_md.lines() {
        if is_fence(line.as_bytes()) {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if want_title && line.starts_with("# ") {
            out.push_str(line.trim_end());
            out.push_str("\n\n");
            want_title = false;
        } else if line.starts_with("## ") {
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push('\n');
            }
            out.push_str(line.trim_end());
            out.push('\n');
        } else if chk_line(line.as_bytes()).is_some() {
            let text = line.trim_start()[12..].trim_start();
            out.push_str(&format!("- [ ] CHK{next:03} {text}\n"));
            next += 1;
        }
    }
    out
}
