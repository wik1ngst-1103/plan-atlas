use std::path::{Path, PathBuf};
use std::process::Command;

use plan_atlas::evidence::verify::{cmd_hash, verify_commit};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// Canonical path as `verify_commit` reports it (no `\\?\` prefix on Windows).
fn canonical(p: &Path) -> PathBuf {
    let c = std::fs::canonicalize(p).unwrap();
    let s = c.to_string_lossy();
    PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s).to_string())
}

fn temp_repo() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    git(p, &["init", "-q"]);
    git(p, &["config", "user.name", "Test"]);
    git(p, &["config", "user.email", "test@example.com"]);
    git(p, &["config", "commit.gpgsign", "false"]);
    std::fs::write(p.join("a.rs"), "fn a() {}\n").unwrap();
    std::fs::write(p.join("b.rs"), "fn b() {}\n").unwrap();
    git(p, &["add", "a.rs", "b.rs"]);
    git(p, &["commit", "-q", "-m", "two files"]);
    let sha = git(p, &["rev-parse", "HEAD"]);
    (dir, sha)
}

#[test]
fn cmd_hash_ignores_spacing() {
    assert_eq!(
        cmd_hash("  cargo   test\treview "),
        cmd_hash("cargo test review")
    );
}

#[test]
fn cmd_hash_differs_on_content() {
    assert_ne!(cmd_hash("cargo test"), cmd_hash("cargo test --lib"));
}

#[test]
fn real_commit_is_verified() {
    let (dir, sha) = temp_repo();
    let c = verify_commit(dir.path(), &sha[..7]);
    assert!(c.verified, "{c:?}");
    assert_eq!(c.sha.len(), 40);
    assert_eq!(c.sha, sha);
    assert_eq!(
        c.repo.as_deref().map(PathBuf::from),
        Some(canonical(dir.path()))
    );
    assert_eq!(c.files, vec!["a.rs".to_string(), "b.rs".to_string()]);
    // A plain path the reader can use: no Windows verbatim prefix.
    let repo = c.repo.unwrap();
    assert!(!repo.starts_with(r"\\?\"), "{repo}");
    assert!(Path::new(&repo).is_dir(), "{repo}");
}

#[test]
fn unknown_sha_is_declared_only() {
    let (dir, _) = temp_repo();
    let c = verify_commit(dir.path(), "deadbeef");
    assert!(!c.verified);
    assert_eq!(c.sha, "deadbeef");
    assert!(c.files.is_empty());
    assert_eq!(c.repo, None);
}

#[test]
fn not_a_repo_is_declared_only() {
    let dir = tempfile::tempdir().unwrap();
    let c = verify_commit(dir.path(), "deadbeef");
    assert!(!c.verified);
    assert_eq!(c.sha, "deadbeef");
    assert!(c.files.is_empty());
}

#[test]
fn hostile_sha_never_reaches_git() {
    let (dir, _) = temp_repo();
    for sha in ["--output=/tmp/x", "HEAD; rm -rf .", "", "zzzz"] {
        let c = verify_commit(dir.path(), sha);
        assert!(!c.verified, "{sha}");
        assert_eq!(c.sha, sha);
        assert!(c.files.is_empty());
    }
}
