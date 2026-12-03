use std::path::{Path, PathBuf};

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use super::plans::{collect_section_text, path_str};
use super::{Store, fold, immediate};
use crate::feature::{Checklist, Doc, Feature, FeatureSummary, Spec};

/// Remove a feature and its search rows. Returns whether it existed.
fn delete_feature(conn: &Connection, id: &str) -> Result<bool> {
    let rowids: Vec<i64> = conn
        .prepare("SELECT fts_rowid FROM feature_fts_rows WHERE feature_id = ?1")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for rowid in rowids {
        conn.execute("DELETE FROM search_fts WHERE rowid = ?1", [rowid])?;
    }
    // feature_fts_rows go with it via ON DELETE CASCADE
    Ok(conn.execute("DELETE FROM features WHERE id = ?1", [id])? > 0)
}

fn insert_fts(conn: &Connection, kind: &str, id: &str, title: &str, body: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO search_fts (kind, ref, title, body) VALUES (?1, ?2, ?3, ?4)",
        params![kind, id, fold(title), fold(body)],
    )?;
    conn.execute(
        "INSERT INTO feature_fts_rows (feature_id, fts_rowid) VALUES (?1, ?2)",
        params![id, conn.last_insert_rowid()],
    )?;
    Ok(())
}

fn spec_text(spec: &Spec) -> String {
    let mut out = String::new();
    collect_section_text(&spec.sections, &mut out);
    out.push_str(&spec.meta.project);
    out.push('\n');
    out.push_str(&spec.meta.feature);
    out
}

fn doc_text(doc: &Doc) -> String {
    let mut out = String::new();
    collect_section_text(&doc.sections, &mut out);
    out
}

fn checklist_text(c: &Checklist) -> String {
    let mut out = c.domain.clone();
    for item in &c.items {
        out.push('\n');
        out.push_str(&item.text);
    }
    out
}

/// `(total, done)` tasks of the plan with this id.
fn task_counts(conn: &Connection, plan_id: Option<&str>) -> Result<(u32, u32)> {
    let Some(plan_id) = plan_id else {
        return Ok((0, 0));
    };
    Ok(conn.query_row(
        "SELECT count(*), coalesce(sum(status = 'done'), 0) FROM tasks WHERE plan_id = ?1",
        [plan_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

impl Store {
    /// Insert or replace a feature and its search rows (kind 'feature'/'doc').
    pub fn upsert_feature(&self, f: &Feature) -> Result<()> {
        let conn = self.conn();
        let tx = immediate(&conn)?;
        let id = f.meta.id.as_str();
        let dir = path_str(&f.dir);
        // a different feature previously at this dir (e.g. id edited in place)
        let stale: Option<String> = tx
            .query_row("SELECT id FROM features WHERE dir = ?1", [&dir], |r| {
                r.get(0)
            })
            .optional()?;
        if let Some(stale) = stale.filter(|s| s != id) {
            delete_feature(&tx, &stale)?;
        }
        delete_feature(&tx, id)?;

        tx.execute(
            "INSERT INTO features (id, project, dir, json) VALUES (?1, ?2, ?3, ?4)",
            params![id, f.meta.project, dir, serde_json::to_string(f)?],
        )?;
        insert_fts(&tx, "feature", id, &f.meta.title, &spec_text(&f.spec))?;
        for c in &f.checklists {
            insert_fts(&tx, "doc", id, &c.title, &checklist_text(c))?;
        }
        for d in &f.docs {
            insert_fts(&tx, "doc", id, &d.title, &doc_text(d))?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Remove the feature indexed at `dir`; returns its id if there was one.
    pub fn delete_feature_by_dir(&self, dir: &Path) -> Result<Option<String>> {
        let conn = self.conn();
        let tx = immediate(&conn)?;
        let id: Option<String> = tx
            .query_row(
                "SELECT id FROM features WHERE dir = ?1",
                [path_str(dir)],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = &id {
            delete_feature(&tx, id)?;
        }
        tx.commit()?;
        Ok(id)
    }

    pub fn get_feature(&self, id: &str) -> Result<Option<Feature>> {
        let json: Option<String> = self
            .conn()
            .query_row("SELECT json FROM features WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(json.map(|j| serde_json::from_str(&j)).transpose()?)
    }

    /// Id of the feature indexed at `dir`.
    pub fn feature_id_at_dir(&self, dir: &Path) -> Result<Option<String>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT id FROM features WHERE dir = ?1",
                [path_str(dir)],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn feature_dir(&self, id: &str) -> Result<Option<PathBuf>> {
        let dir: Option<String> = self
            .conn()
            .query_row("SELECT dir FROM features WHERE id = ?1", [id], |r| r.get(0))
            .optional()?;
        Ok(dir.map(PathBuf::from))
    }

    /// Features (optionally of one project), ordered by id.
    pub fn list_features(&self, project: Option<&str>) -> Result<Vec<FeatureSummary>> {
        let conn = self.conn();
        let jsons: Vec<String> = conn
            .prepare("SELECT json FROM features WHERE ?1 IS NULL OR project = ?1 ORDER BY id")?
            .query_map([project], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        jsons
            .iter()
            .map(|j| {
                let f: Feature = serde_json::from_str(j)?;
                let (total, done) = task_counts(&conn, f.plan_id.as_deref())?;
                Ok(f.summary(total, done))
            })
            .collect()
    }

    pub(super) fn feature_summary(&self, id: &str) -> Result<Option<FeatureSummary>> {
        let Some(f) = self.get_feature(id)? else {
            return Ok(None);
        };
        let (total, done) = task_counts(&self.conn(), f.plan_id.as_deref())?;
        Ok(Some(f.summary(total, done)))
    }

    pub fn all_feature_dirs(&self) -> Result<Vec<PathBuf>> {
        let conn = self.conn();
        let dirs: Vec<String> = conn
            .prepare("SELECT dir FROM features ORDER BY dir")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(dirs.into_iter().map(PathBuf::from).collect())
    }
}
