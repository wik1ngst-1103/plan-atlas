//! Lenient parsers for spec.md, checklists and feature docs. Never panic.

use std::path::Path;

use serde_yaml_ng::Value;

use super::model::*;
use crate::plan::model::Section;
use crate::plan::model::Warning;
use crate::plan::parse::{Heading, build_sections, intro_text, scan_headings, split_frontmatter};
use crate::plan::write::is_fence;

fn decode(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
}

fn h1_of(headings: &[Heading]) -> Option<String> {
    headings
        .iter()
        .find(|h| h.level == 1)
        .map(|h| h.title.clone())
        .filter(|t| !t.is_empty())
}

/// Level-2/3 sections, preceded by an untitled `intro` section holding any
/// text before the first of them (so it is shown and searchable).
fn doc_sections(body: &str, headings: &[Heading]) -> Vec<Section> {
    let mut sections = build_sections(body, headings);
    let intro = intro_text(body, headings);
    if !intro.is_empty() {
        sections.insert(
            0,
            Section {
                level: 2,
                title: String::new(),
                anchor: "intro".to_string(),
                body_md: intro,
                children: Vec::new(),
            },
        );
    }
    sections
}

fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn get_str(map: &serde_yaml_ng::Mapping, key: &str) -> Option<String> {
    map.get(key).and_then(scalar)
}

fn yaml_map(y: &str) -> Result<serde_yaml_ng::Mapping, String> {
    match serde_yaml_ng::from_str::<Value>(y).map_err(|e| e.to_string())? {
        Value::Mapping(m) => Ok(m),
        _ => Err("frontmatter is not a mapping".to_string()),
    }
}

pub fn parse_spec(bytes: &[u8], dir: &Path) -> Spec {
    let text = decode(bytes);
    let mut warnings = Vec::new();
    let (fm_text, body) = split_frontmatter(&text);
    let map = match fm_text {
        None => {
            warnings.push(Warning::new(
                "missing_frontmatter",
                "no YAML frontmatter found",
            ));
            None
        }
        Some(y) => match yaml_map(y) {
            Ok(m) => Some(m),
            Err(e) => {
                warnings.push(Warning::new(
                    "invalid_frontmatter",
                    format!("frontmatter could not be parsed: {e}"),
                ));
                None
            }
        },
    };
    let map = map.unwrap_or_default();

    let headings = scan_headings(body);
    let dir_name = dir
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let project = get_str(&map, "project").unwrap_or_else(|| {
        dir.parent()
            .and_then(Path::file_name)
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    let num: String = dir_name.chars().take(3).collect();
    let h1 = h1_of(&headings).map(|t| {
        t.strip_prefix("Feature Specification: ")
            .map_or(t.clone(), str::to_string)
    });

    let mut bad = |field: &str| {
        warnings.push(Warning::new(
            "invalid_frontmatter",
            format!("frontmatter field '{field}' ignored"),
        ));
    };
    let status = match map.get("status") {
        None | Some(Value::Null) => FeatureStatus::Draft,
        Some(v) => serde_yaml_ng::from_value(v.clone()).unwrap_or_else(|_| {
            bad("status");
            FeatureStatus::Draft
        }),
    };
    let track: Track = match map.get("track") {
        None | Some(Value::Null) => Track::default(),
        Some(v) => serde_yaml_ng::from_value(v.clone())
            .ok()
            .unwrap_or_else(|| {
                bad("track");
                Track::default()
            }),
    };
    let converge: Vec<ConvergeRound> = match map.get("converge") {
        None | Some(Value::Null) => Vec::new(),
        Some(v) => serde_yaml_ng::from_value(v.clone())
            .ok()
            .unwrap_or_else(|| {
                bad("converge");
                Vec::new()
            }),
    };

    let kind = match map.get("kind") {
        None | Some(Value::Null) => FeatureKind::Feature,
        Some(v) => serde_yaml_ng::from_value(v.clone()).unwrap_or_else(|_| {
            bad("kind");
            FeatureKind::Feature
        }),
    };
    let changes: Vec<SpecChange> = match map.get("changes") {
        None | Some(Value::Null) => Vec::new(),
        Some(v) => serde_yaml_ng::from_value(v.clone())
            .ok()
            .unwrap_or_else(|| {
                bad("changes");
                Vec::new()
            }),
    };

    let meta = FeatureMeta {
        id: get_str(&map, "id").unwrap_or_else(|| format!("FEAT-{project}-{num}")),
        feature: get_str(&map, "feature").unwrap_or_else(|| dir_name.clone()),
        title: get_str(&map, "title")
            .or(h1)
            .unwrap_or_else(|| dir_name.clone()),
        project,
        kind,
        status,
        created: get_str(&map, "created"),
        track,
        converge,
        changes,
    };

    let stories = headings
        .iter()
        .filter(|h| h.level == 3)
        .filter_map(|h| parse_story(&h.title))
        .collect();
    let requirements = body.lines().filter_map(parse_requirement).collect();

    Spec {
        meta,
        stories,
        requirements,
        needs_clarification: body.matches("[NEEDS CLARIFICATION").count() as u32,
        has_clarifications: headings
            .iter()
            .any(|h| h.level == 2 && h.title == "Clarifications"),
        sections: doc_sections(body, &headings),
        warnings,
    }
}

/// `User Story 1 - Title (Priority: P1)`
fn parse_story(title: &str) -> Option<Story> {
    let rest = title.strip_prefix("User Story ")?;
    let (n, rest) = rest.split_once(" - ")?;
    if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let rest = rest.trim();
    let (name, priority) = match rest.rfind("(Priority:") {
        Some(i) if rest.ends_with(')') => (
            rest[..i].trim(),
            Some(
                rest[i + "(Priority:".len()..rest.len() - 1]
                    .trim()
                    .to_string(),
            ),
        ),
        _ => (rest, None),
    };
    Some(Story {
        id: format!("US{n}"),
        title: name.to_string(),
        priority,
    })
}

fn parse_requirement(line: &str) -> Option<Requirement> {
    for prefix in ["FR", "SC"] {
        let marker = format!("**{prefix}-");
        let Some(i) = line.find(&marker) else {
            continue;
        };
        let after = &line[i + marker.len()..];
        let digits = after.get(..3)?;
        if !digits.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Some(text) = after[3..].strip_prefix("**:") {
            return Some(Requirement {
                id: format!("{prefix}-{digits}"),
                text: text.trim().to_string(),
            });
        }
    }
    None
}

pub fn parse_checklist(bytes: &[u8], domain: &str) -> Checklist {
    let text = decode(bytes);
    let (_, body) = split_frontmatter(&text);
    let title = h1_of(&scan_headings(body)).unwrap_or_else(|| domain.to_string());
    let mut items = Vec::new();
    let mut in_fence = false;
    for line in body.lines() {
        if is_fence(line.as_bytes()) {
            in_fence = !in_fence;
            continue;
        }
        if !in_fence && let Some(item) = parse_item(line) {
            items.push(item);
        }
    }
    Checklist {
        domain: domain.to_string(),
        title,
        items,
    }
}

fn parse_item(line: &str) -> Option<ChecklistItem> {
    let rest = line.trim_start().strip_prefix("- [")?;
    let mut chars = rest.chars();
    let checked = match chars.next()? {
        ' ' => false,
        'x' | 'X' => true,
        _ => return None,
    };
    let rest = chars.as_str().strip_prefix("] CHK")?;
    let digits = rest.get(..3)?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut text = rest[3..].strip_prefix(' ')?.trim_end();
    let mut refs = Vec::new();
    if text.ends_with(']')
        && let Some(i) = text.rfind('[')
    {
        refs = text[i + 1..text.len() - 1]
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        text = text[..i].trim_end();
    }
    Some(ChecklistItem {
        id: format!("CHK{digits}"),
        text: text.to_string(),
        checked,
        refs,
    })
}

pub fn parse_doc(bytes: &[u8], rel: &str) -> Doc {
    let text = decode(bytes);
    let (fm_text, body) = split_frontmatter(&text);
    let map = fm_text.and_then(|y| yaml_map(y).ok()).unwrap_or_default();
    let headings = scan_headings(body);
    let stem = Path::new(rel)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    Doc {
        path: rel.to_string(),
        title: get_str(&map, "title")
            .or_else(|| h1_of(&headings))
            .unwrap_or(stem),
        task: get_str(&map, "task"),
        step: map
            .get("step")
            .and_then(|v| serde_yaml_ng::from_value(v.clone()).ok()),
        tasks_hash: get_str(&map, "tasks_hash"),
        sections: doc_sections(body, &headings),
    }
}
