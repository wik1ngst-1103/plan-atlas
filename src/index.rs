//! Keeps the SQLite index in sync with the Markdown plan files and feature
//! folders: a full scan at startup plus a debounced file watcher for live
//! updates.
//!
//! A feature folder (`<project>/NNN-slug/` containing `spec.md`) is always
//! indexed as a whole: its spec, plan, checklists and docs. Deleting `spec.md`
//! drops the feature live; the folder's other `.md` files become plans again
//! on the next full scan.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use notify_debouncer_full::notify::{EventKind, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use tokio::sync::broadcast;

use crate::config::Paths;
use crate::events::LiveEvent;
use crate::feature::layout::{FileKind, classify, feature_dir_of, is_feature_dir_name};
use crate::feature::load_feature_with;
use crate::lineage::{check_fixes, fixes_target};
use crate::plan::{Plan, parse_plan, validate};
use crate::store::Store;
use crate::taxonomy::Taxonomy;

const BATCH: usize = 200;
const DEBOUNCE: Duration = Duration::from_millis(300);
const SPEC_FILE: &str = "spec.md";
const PLAN_FILE: &str = "plan.md";

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ScanReport {
    /// Plans indexed, including those of feature folders.
    pub indexed: usize,
    /// Feature folders indexed.
    pub features: usize,
    /// Stale plans and features removed.
    pub removed: usize,
    /// One entry per warning, formatted `path: code: message`.
    pub warnings: Vec<String>,
}

/// Keeps the debouncer (and thus the watch) alive; dropping it stops watching.
pub struct WatchHandle {
    _debouncer: Debouncer<notify_debouncer_full::notify::RecommendedWatcher, RecommendedCache>,
}

pub struct Indexer {
    paths: Paths,
    store: Arc<Store>,
    tax: Arc<Taxonomy>,
}

/// Only visible `*.md` files classified as plans count as plan files.
fn is_plan_file(root: &Path, path: &Path) -> bool {
    classify(root, path) == Some(FileKind::Plan)
}

/// The plans root as configured and canonicalized: watchers may report
/// either form (macOS FSEvents reports `/private/var/...`, symlinked homes
/// resolve to their target).
fn watch_roots(plans: &Path) -> Vec<PathBuf> {
    let mut roots = vec![plans.to_path_buf()];
    if let Ok(c) = std::fs::canonicalize(plans)
        && c != plans
    {
        roots.push(c);
    }
    roots
}

/// Whichever of `roots` contains `path`.
fn watched_root<'a>(roots: &'a [PathBuf], path: &Path) -> Option<&'a PathBuf> {
    roots.iter().find(|r| path.starts_with(r))
}

/// `path` re-rooted onto the configured plans root (`roots[0]`), the form
/// `full_scan` stores: a removal reported through the canonical root must
/// still find the plan indexed under the configured one.
fn configured_path(roots: &[PathBuf], path: &Path) -> Option<PathBuf> {
    let root = watched_root(roots, path)?;
    Some(roots[0].join(path.strip_prefix(root).ok()?))
}

/// `<root>/<project>/<NNN-slug>` for a visible path at or below such a dir,
/// whether or not it (still) contains `spec.md`.
fn feature_dir_candidate(root: &Path, path: &Path) -> Option<PathBuf> {
    let mut comps = path.strip_prefix(root).ok()?.components();
    let mut dir = root.to_path_buf();
    for _ in 0..2 {
        let std::path::Component::Normal(name) = comps.next()? else {
            return None;
        };
        dir.push(name);
    }
    let name = dir.file_name()?.to_str()?;
    let project = dir.parent()?.file_name()?.to_string_lossy();
    let visible = !project.starts_with('.')
        && path
            .strip_prefix(&dir)
            .ok()?
            .components()
            .all(|c| !c.as_os_str().to_string_lossy().starts_with('.'));
    (visible && is_feature_dir_name(name)).then_some(dir)
}

/// Plan files outside feature folders go to `plans`; feature folders (dirs
/// directly under a project dir that match and hold `spec.md`) to `features`.
fn collect_md(root: &Path, dir: &Path, plans: &mut Vec<PathBuf>, features: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_dir() {
            if feature_dir_candidate(root, &path).as_ref() == Some(&path)
                && path.join(SPEC_FILE).is_file()
            {
                features.push(path);
            } else {
                collect_md(root, &path, plans, features);
            }
        } else if is_plan_file(root, &path) {
            plans.push(path);
        }
    }
}

impl Indexer {
    pub fn new(paths: Paths, store: Arc<Store>, tax: Arc<Taxonomy>) -> Self {
        Indexer { paths, store, tax }
    }

    pub fn full_scan(&self) -> Result<ScanReport> {
        let mut files = Vec::new();
        let mut feature_dirs = Vec::new();
        collect_md(
            &self.paths.plans,
            &self.paths.plans,
            &mut files,
            &mut feature_dirs,
        );

        let mut report = ScanReport::default();
        let mut batch = Vec::with_capacity(BATCH);
        for file in &files {
            match load_plan(&self.tax, &self.paths.plans, file) {
                Ok(plan) => {
                    report.warnings.extend(
                        plan.warnings
                            .iter()
                            .map(|w| format!("{}: {}: {}", file.display(), w.code, w.message)),
                    );
                    batch.push(plan);
                    if batch.len() >= BATCH {
                        self.flush(&mut batch, &mut report)?;
                    }
                }
                Err(e) => eprintln!("plan-atlas: skipping {}: {e:#}", file.display()),
            }
        }
        self.flush(&mut batch, &mut report)?;

        // A feature that fails to load keeps its previous index rows, so its
        // plan.md counts as seen. Stale plans go before features are indexed:
        // a removed fix plan must not count toward its feature.
        let mut seen_plans: HashSet<PathBuf> = files.into_iter().collect();
        seen_plans.extend(feature_dirs.iter().map(|d| d.join(PLAN_FILE)));
        for path in self.store.all_paths()? {
            if !seen_plans.contains(&path) {
                self.store.delete_by_path(&path)?;
                report.removed += 1;
            }
        }
        for dir in &feature_dirs {
            match index_feature(&self.store, &self.tax, dir) {
                Ok(Some((_, plan))) => {
                    report.features += 1;
                    if let Some(plan) = plan {
                        report.indexed += 1;
                        report.warnings.extend(plan.warnings.iter().map(|w| {
                            format!("{}: {}: {}", plan.source_path.display(), w.code, w.message)
                        }));
                    }
                }
                Ok(None) => {}
                Err(e) => eprintln!("plan-atlas: skipping feature {}: {e:#}", dir.display()),
            }
        }

        let seen_features: HashSet<&PathBuf> = feature_dirs.iter().collect();
        for dir in self.store.all_feature_dirs()? {
            if !seen_features.contains(&dir) && self.store.delete_feature_by_dir(&dir)?.is_some() {
                report.removed += 1;
            }
        }
        Ok(report)
    }

    fn flush(&self, batch: &mut Vec<Plan>, report: &mut ScanReport) -> Result<()> {
        if batch.is_empty() {
            return Ok(());
        }
        self.store.upsert_plans(batch)?;
        report.indexed += batch.len();
        batch.clear();
        Ok(())
    }

    pub fn watch(self, tx: broadcast::Sender<LiveEvent>) -> Result<WatchHandle> {
        let Indexer { paths, store, tax } = self;
        let roots = watch_roots(&paths.plans);
        // Tick once per debounce period (the default ticks 4x as often).
        let mut debouncer =
            new_debouncer(DEBOUNCE, Some(DEBOUNCE), move |res: DebounceEventResult| {
                let events = match res {
                    Ok(events) => events,
                    Err(errs) => {
                        for e in errs {
                            eprintln!("plan-atlas: watch error: {e}");
                        }
                        return;
                    }
                };
                let mut seen = HashSet::new();
                // feature dir -> whether its plan.md was touched
                let mut feature_dirs: BTreeMap<PathBuf, bool> = BTreeMap::new();
                for ev in events {
                    if matches!(ev.kind, EventKind::Access(_)) {
                        continue;
                    }
                    for path in &ev.paths {
                        let Some(path) = configured_path(&roots, path) else {
                            continue;
                        };
                        if !seen.insert(path.clone()) {
                            continue;
                        }
                        let root = &roots[0];
                        let path = &path;
                        let dir = feature_dir_candidate(root, path);
                        if let Some(dir) = &dir {
                            let plan = *path == dir.join(PLAN_FILE);
                            *feature_dirs.entry(dir.clone()).or_default() |= plan;
                        }
                        // Files of a live feature folder are handled with the folder.
                        let in_feature = dir.is_some_and(|d| d.join(SPEC_FILE).is_file());
                        if !in_feature && is_plan_file(root, path) {
                            handle_path(&store, &tax, &tx, root, path);
                        }
                    }
                }
                for (dir, plan_touched) in feature_dirs {
                    handle_feature_dir(&store, &tax, &tx, &dir, plan_touched);
                }
            })
            .context("creating file watcher")?;
        debouncer
            .watch(&paths.plans, RecursiveMode::Recursive)
            .with_context(|| format!("watching {}", paths.plans.display()))?;
        Ok(WatchHandle {
            _debouncer: debouncer,
        })
    }
}

/// A flat plan file, with structure and `fixes` warnings.
fn load_plan(tax: &Taxonomy, root: &Path, path: &Path) -> Result<Plan> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let mut plan = parse_plan(&bytes, path);
    let extra = validate(&plan, tax);
    plan.warnings.extend(extra);
    let fixes = check_fixes(root, &plan);
    plan.warnings.extend(fixes);
    Ok(plan)
}

/// Reindex the feature with this id, if it is indexed and still on disk.
fn reindex_feature_id(store: &Store, tax: &Taxonomy, feature_id: &str) -> Result<bool> {
    match store.feature_dir(feature_id)? {
        Some(dir) if dir.join(SPEC_FILE).is_file() => {
            Ok(index_feature(store, tax, &dir)?.is_some())
        }
        _ => Ok(false),
    }
}

/// Upsert a flat plan; when it is (or was) a fix plan, reindex the
/// feature(s) it targets (spec-lineage §5.2). Returns the reindexed ids.
fn upsert_flat_plan(store: &Store, tax: &Taxonomy, plan: &Plan) -> Result<Vec<String>> {
    let before = store.fixes_feature_at_path(&plan.source_path)?;
    store.upsert_plan(plan)?;
    let after = fixes_target(&plan.fixes);
    let mut targets: Vec<String> = before.into_iter().chain(after).collect();
    targets.dedup();
    let mut done = Vec::new();
    for t in targets {
        if reindex_feature_id(store, tax, &t)? {
            done.push(t);
        }
    }
    Ok(done)
}

/// Drop the plan indexed at `path`; reindex the feature it fixed, if any.
/// Returns (removed plan id, reindexed feature id).
fn remove_flat_plan(
    store: &Store,
    tax: &Taxonomy,
    path: &Path,
) -> Result<(Option<String>, Option<String>)> {
    let id = store.plan_id_at_path(path)?;
    let target = store.fixes_feature_at_path(path)?;
    store.delete_by_path(path)?;
    let mut reindexed = None;
    if let Some(t) = target
        && reindex_feature_id(store, tax, &t)?
    {
        reindexed = Some(t);
    }
    Ok((id, reindexed))
}

/// Load a feature folder and upsert its plan (with `feature` set) and the
/// feature. `None` (after dropping any feature indexed at `dir`) when
/// `spec.md` is missing.
fn index_feature(
    store: &Store,
    tax: &Taxonomy,
    dir: &Path,
) -> Result<Option<(String, Option<Plan>)>> {
    if !dir.join(SPEC_FILE).is_file() {
        store.delete_feature_by_dir(dir)?;
        return Ok(None);
    }
    let (feature, mut plan) = load_feature_with(tax, dir, |id| store.fix_plans_for(id))?;
    match plan.as_mut() {
        Some(p) => {
            if p.feature.is_none() {
                p.feature = Some(feature.meta.feature.clone());
            }
            store.upsert_plan(p)?;
        }
        None => store.delete_by_path(&dir.join(PLAN_FILE))?,
    }
    store.upsert_feature(&feature)?;
    Ok(Some((feature.meta.id, plan)))
}

/// Index a whole feature folder; returns the feature id, or `None` when
/// `spec.md` is missing (the feature indexed at `dir`, if any, is removed).
pub fn index_feature_dir(store: &Store, tax: &Taxonomy, dir: &Path) -> Result<Option<String>> {
    Ok(index_feature(store, tax, dir)?.map(|(id, _)| id))
}

/// Read, parse, validate and upsert one plan file. Returns the plan id, or
/// `None` when `path` is not an existing file (nothing to index). A file in
/// a feature folder reindexes the whole folder (its derived state depends on
/// the plan), returning the id of the folder's plan when `path` is it.
/// `root` is the plans root.
pub fn index_file(
    store: &Store,
    tax: &Taxonomy,
    root: &Path,
    path: &Path,
) -> Result<Option<String>> {
    if !path.is_file() {
        return Ok(None);
    }
    if let Some(dir) = feature_dir_of(root, path) {
        let plan = index_feature(store, tax, &dir)?.and_then(|(_, plan)| plan);
        return Ok(plan.filter(|_| path == dir.join(PLAN_FILE)).map(|p| p.id));
    }
    let plan = load_plan(tax, root, path)?;
    upsert_flat_plan(store, tax, &plan)?;
    Ok(Some(plan.id))
}

/// Reindex a feature folder touched in one debounce batch; emits
/// `FeatureChanged` and, when its plan.md was touched, `PlanChanged`.
fn handle_feature_dir(
    store: &Store,
    tax: &Taxonomy,
    tx: &broadcast::Sender<LiveEvent>,
    dir: &Path,
    mut plan_touched: bool,
) {
    let plan_path = dir.join(PLAN_FILE);
    let plan_before = store.plan_id_at_path(&plan_path).ok().flatten();
    let result = if dir.join(SPEC_FILE).is_file() {
        index_feature_dir(store, tax, dir)
    } else {
        // No longer a feature: a plan.md still there is a flat plan, handled
        // per path. A folder moved away is reported only as the dir itself,
        // so drop its vanished plan here.
        plan_touched = false;
        if !plan_path.exists() && plan_before.is_some() {
            plan_touched = true;
            if let Err(e) = store.delete_by_path(&plan_path) {
                eprintln!("plan-atlas: removing {}: {e:#}", plan_path.display());
            }
        }
        store.delete_feature_by_dir(dir)
    };
    match result {
        Ok(Some(feature_id)) => {
            let _ = tx.send(LiveEvent::FeatureChanged { feature_id });
        }
        Ok(None) => {}
        Err(e) => eprintln!("plan-atlas: indexing feature {}: {e:#}", dir.display()),
    }
    if plan_touched {
        let plan_after = store.plan_id_at_path(&plan_path).ok().flatten();
        if let Some(plan_id) = plan_after.or(plan_before) {
            let _ = tx.send(LiveEvent::PlanChanged { plan_id });
        }
    }
}

fn handle_path(
    store: &Store,
    tax: &Taxonomy,
    tx: &broadcast::Sender<LiveEvent>,
    root: &Path,
    path: &Path,
) {
    let emit = |plan_id: String| {
        let _ = tx.send(LiveEvent::PlanChanged { plan_id });
    };
    let emit_feature = |feature_id: String| {
        let _ = tx.send(LiveEvent::FeatureChanged { feature_id });
    };
    if path.is_file() {
        let indexed = load_plan(tax, root, path).and_then(|plan| {
            let features = upsert_flat_plan(store, tax, &plan)?;
            Ok((plan.id, features))
        });
        match indexed {
            Ok((id, features)) => {
                features.into_iter().for_each(emit_feature);
                emit(id);
            }
            Err(e) => eprintln!("plan-atlas: indexing {}: {e:#}", path.display()),
        }
    } else {
        match remove_flat_plan(store, tax, path) {
            Ok((id, feature)) => {
                feature.into_iter().for_each(emit_feature);
                id.into_iter().for_each(emit);
            }
            Err(e) => eprintln!("plan-atlas: removing {}: {e:#}", path.display()),
        }
    }
}

// The only test here needs Unix symlinks.
#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn is_watched_plan_file(roots: &[PathBuf], path: &Path) -> bool {
        watched_root(roots, path).is_some_and(|root| is_plan_file(root, path))
    }

    #[test]
    fn watched_paths_match_canonical_root() {
        let t = tempfile::tempdir().unwrap();
        let real = t.path().join("real/.plan-atlas/plans");
        std::fs::create_dir_all(&real).unwrap();
        let link = t.path().join("home");
        std::os::unix::fs::symlink(t.path().join("real"), &link).unwrap();
        let roots = watch_roots(&link.join(".plan-atlas/plans"));
        let canon = std::fs::canonicalize(&real).unwrap();
        // Reported through the canonical path (like macOS /private/var).
        assert!(is_watched_plan_file(&roots, &canon.join("proj/a.md")));
        assert!(is_watched_plan_file(
            &roots,
            &link.join(".plan-atlas/plans/proj/a.md")
        ));
        assert!(!is_watched_plan_file(
            &roots,
            &canon.join("proj/.hidden.md")
        ));
        assert!(!is_watched_plan_file(&roots, &canon.join("proj/a.txt")));
        assert!(!is_watched_plan_file(&roots, Path::new("/elsewhere/a.md")));
    }
}

#[cfg(test)]
mod path_tests {
    use super::*;

    #[test]
    fn events_under_the_canonical_root_map_to_the_configured_root() {
        let configured = PathBuf::from("/var/home/plans");
        let roots = vec![configured.clone(), PathBuf::from("/private/var/home/plans")];
        // macOS FSEvents reports `/private/var/...`; the store keeps the
        // configured form that `full_scan` wrote.
        assert_eq!(
            configured_path(&roots, Path::new("/private/var/home/plans/shop/fix.md")),
            Some(configured.join("shop/fix.md"))
        );
        assert_eq!(
            configured_path(&roots, Path::new("/var/home/plans/shop/fix.md")),
            Some(configured.join("shop/fix.md"))
        );
        assert_eq!(configured_path(&roots, Path::new("/elsewhere/a.md")), None);
    }
}
