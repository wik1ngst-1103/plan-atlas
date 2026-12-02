-- v2 -> v3: feature folders. `plans.feature` is added from Rust (guarded by
-- pragma table_info, since ALTER TABLE ADD COLUMN is not idempotent).
CREATE TABLE IF NOT EXISTS features (
    id TEXT PRIMARY KEY,
    project TEXT NOT NULL,
    dir TEXT NOT NULL UNIQUE,
    json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS features_project ON features(project);

-- rowids of a feature's search_fts rows (kind 'feature' and 'doc'), like fts_rows
CREATE TABLE IF NOT EXISTS feature_fts_rows (
    feature_id TEXT NOT NULL REFERENCES features(id) ON DELETE CASCADE,
    fts_rowid INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS feature_fts_rows_feature ON feature_fts_rows(feature_id);
