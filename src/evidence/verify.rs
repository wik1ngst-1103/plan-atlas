//! Checking what the agent declared: commits against the git repository
//! (spec §7.1) and check commands by hash (spec §7.2).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::model::CommitEvidence;

/// Every `git` call is bounded by this (spec §7.1).
const GIT_TIMEOUT: Duration = Duration::from_secs(2);
/// At most this many changed files are kept per commit (spec §4.2).
pub const MAX_FILES: usize = 200;

/// blake3 hex of the command with outer whitespace trimmed and every
/// whitespace run collapsed to one space.
pub fn cmd_hash(command: &str) -> String {
    let normalized = command.split_whitespace().collect::<Vec<_>>().join(" ");
    blake3::hash(normalized.as_bytes()).to_hex().to_string()
}

fn is_hex_sha(sha: &str) -> bool {
    (4..=40).contains(&sha.len()) && sha.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Run `git <args>` in `cwd`; stdout on exit status 0 within the timeout.
/// The child is killed when it runs too long.
fn run_git(cwd: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let mut child = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    // Read on a thread so a full pipe cannot block the child past the deadline.
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });
    let deadline = Instant::now() + GIT_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let out = reader.join().ok()?;
    status.success().then_some(out)
}

fn git_line(cwd: &Path, args: &[&str]) -> Option<String> {
    let out = run_git(cwd, args)?;
    let s = String::from_utf8(out).ok()?;
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

/// Canonical form of the repository root, without the `\\?\` prefix Windows adds.
fn display_root(root: &str) -> String {
    let p = std::fs::canonicalize(root).unwrap_or_else(|_| PathBuf::from(root));
    let s = p.to_string_lossy();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

/// The top level of the git repository containing `cwd`, in the form
/// [`verify_commit`] records in `CommitEvidence.repo`; None outside a
/// repository or when git fails.
pub fn repo_root(cwd: &Path) -> Option<String> {
    git_line(cwd, &["rev-parse", "--show-toplevel"]).map(|r| display_root(&r))
}

/// Never fails. `sha` must match ^[0-9a-fA-F]{4,40}$ or git is not run.
pub fn verify_commit(cwd: &Path, sha: &str) -> CommitEvidence {
    let declared = || CommitEvidence {
        sha: sha.to_string(),
        verified: false,
        repo: None,
        files: vec![],
    };
    if !is_hex_sha(sha) {
        return declared();
    }
    let spec = format!("{sha}^{{commit}}");
    let Some(full) = git_line(cwd, &["rev-parse", "--verify", "--quiet", &spec]) else {
        return declared();
    };
    if full.len() != 40 || !is_hex_sha(&full) {
        return declared();
    }
    let Some(root) = git_line(cwd, &["rev-parse", "--show-toplevel"]) else {
        return declared();
    };
    let files = run_git(
        cwd,
        &[
            "diff-tree",
            "--no-commit-id",
            "--name-only",
            "-r",
            "-z",
            "--root",
            &full,
        ],
    )
    .map(|out| {
        out.split(|b| *b == 0)
            .filter(|f| !f.is_empty())
            .take(MAX_FILES)
            .map(|f| String::from_utf8_lossy(f).into_owned())
            .collect()
    })
    .unwrap_or_default();
    CommitEvidence {
        sha: full,
        verified: true,
        repo: Some(display_root(&root)),
        files,
    }
}
