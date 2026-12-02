//! Feature folder layout and classification of files under the plans root.

use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Plan,
    Constitution,
    Spec,
    Checklist,
    Doc,
}

/// `^\d{3}-[a-z0-9]+(-[a-z0-9]+)*$`
pub fn is_feature_dir_name(name: &str) -> bool {
    let b = name.as_bytes();
    if b.len() < 5 || !b[..3].iter().all(u8::is_ascii_digit) || b[3] != b'-' {
        return false;
    }
    name[4..].split('-').all(|seg| {
        !seg.is_empty()
            && seg
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    })
}

/// Visible path components of `path` relative to `root`; None if outside
/// `root` or any component is hidden.
fn rel_components(root: &Path, path: &Path) -> Option<Vec<String>> {
    let rel = path.strip_prefix(root).ok()?;
    let mut out = Vec::new();
    for c in rel.components() {
        let Component::Normal(s) = c else { return None };
        let s = s.to_string_lossy().into_owned();
        if s.starts_with('.') {
            return None;
        }
        out.push(s);
    }
    Some(out)
}

fn feature_dir_from(root: &Path, comps: &[String]) -> Option<PathBuf> {
    if comps.len() < 3 || !is_feature_dir_name(&comps[1]) {
        return None;
    }
    let dir = root.join(&comps[0]).join(&comps[1]);
    dir.join("spec.md").is_file().then_some(dir)
}

/// The feature dir containing `path` (a dir directly under a project dir whose
/// name matches and which contains spec.md), if any.
pub fn feature_dir_of(root: &Path, path: &Path) -> Option<PathBuf> {
    feature_dir_from(root, &rel_components(root, path)?)
}

/// `root` = paths.plans. None for non-.md, hidden, or outside root.
pub fn classify(root: &Path, path: &Path) -> Option<FileKind> {
    if path.extension().and_then(|e| e.to_str()) != Some("md") {
        return None;
    }
    let comps = rel_components(root, path)?;
    if comps.is_empty() {
        return None;
    }
    if comps.len() == 2 && comps[1] == "constitution.md" {
        return Some(FileKind::Constitution);
    }
    if feature_dir_from(root, &comps).is_none() {
        return Some(FileKind::Plan);
    }
    let rest = &comps[2..];
    Some(match rest {
        [f] if f == "spec.md" => FileKind::Spec,
        [f] if f == "plan.md" => FileKind::Plan,
        [d, _] if d == "checklists" => FileKind::Checklist,
        _ => FileKind::Doc,
    })
}
