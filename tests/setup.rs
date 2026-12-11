//! `setup` / `uninstall-claude`: skill, hooks merge into settings.json, MCP
//! registration. Every test uses a temp claude home and a fake `claude` CLI.

use std::fs;
use std::path::Path;

use plan_atlas::setup::{
    McpStatus, SKILL_TEMPLATE, STEP_SKILLS, install, is_ephemeral_exe, merge_hooks, refresh_hooks,
    refresh_skills, render_skill, uninstall,
};
use plan_atlas::taxonomy::Taxonomy;
use serde_json::{Value, json};

const BIN: &str = "/opt/plan atlas/bin/plan-atlas";
const EVENTS: [&str; 6] = [
    "PreToolUse",
    "SubagentStart",
    "SubagentStop",
    "SessionEnd",
    "PostToolUse",
    "PostToolUseFailure",
];

fn user_settings() -> Value {
    json!({
        "theme": "dark",
        "permissions": { "allow": ["Bash(ls:*)"] },
        "hooks": {
            "PreToolUse": [
                { "matcher": "Bash", "hooks": [{ "type": "command", "command": "/usr/bin/guard.sh" }] }
            ],
            "Stop": [ { "hooks": [{ "type": "command", "command": "notify-send done" }] } ]
        },
        "model": "opus"
    })
}

fn our_commands(v: &Value, event: &str) -> Vec<String> {
    v["hooks"][event]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|g| g["hooks"].as_array().cloned().unwrap_or_default())
        .filter_map(|h| h["command"].as_str().map(str::to_string))
        .filter(|c| c.replace('"', "").contains("plan-atlas hook"))
        .collect()
}

#[test]
fn merge_preserves_user_hooks() {
    let merged = merge_hooks(user_settings(), Path::new(BIN));
    // Other keys survive, in their original order.
    let keys: Vec<&String> = merged.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["theme", "permissions", "hooks", "model"]);
    assert_eq!(merged["permissions"], user_settings()["permissions"]);
    assert_eq!(merged["hooks"]["Stop"], user_settings()["hooks"]["Stop"]);
    // The user's PreToolUse group stays first; ours is appended.
    let pre = merged["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(pre.len(), 2);
    assert_eq!(pre[0], user_settings()["hooks"]["PreToolUse"][0]);
    assert_eq!(
        pre[1],
        json!({ "matcher": "*", "hooks": [{
            "type": "command", "command": format!("\"{BIN}\" hook"), "timeout": 5
        }] })
    );
    for ev in ["SubagentStart", "SubagentStop", "SessionEnd"] {
        let groups = merged["hooks"][ev].as_array().unwrap();
        assert_eq!(groups.len(), 1, "{ev}");
        assert!(groups[0].get("matcher").is_none(), "{ev} has no matcher");
        assert_eq!(our_commands(&merged, ev), [format!("\"{BIN}\" hook")]);
    }
}

#[test]
fn merge_is_idempotent() {
    let once = merge_hooks(user_settings(), Path::new(BIN));
    let twice = merge_hooks(once.clone(), Path::new(BIN));
    assert_eq!(once, twice);
    // Starting from nothing works too.
    let empty_once = merge_hooks(json!({}), Path::new(BIN));
    assert_eq!(empty_once.clone(), merge_hooks(empty_once, Path::new(BIN)));
}

#[test]
fn merge_updates_moved_binary_in_place() {
    let old = merge_hooks(user_settings(), Path::new("/old/plan-atlas"));
    let new = merge_hooks(old, Path::new(BIN));
    for ev in EVENTS {
        assert_eq!(our_commands(&new, ev), [format!("\"{BIN}\" hook")], "{ev}");
    }
    assert_eq!(new["hooks"]["PreToolUse"].as_array().unwrap().len(), 2);
}

#[test]
fn invalid_json_aborts_without_write() {
    let home = tempfile::tempdir().unwrap();
    let settings = home.path().join("settings.json");
    fs::write(&settings, "{ \"theme\": \"dark\", ").unwrap();
    let err = install(
        home.path(),
        Path::new(BIN),
        &Taxonomy::embedded_default(),
        None,
    );
    assert!(err.is_err());
    assert_eq!(
        fs::read_to_string(&settings).unwrap(),
        "{ \"theme\": \"dark\", "
    );
    let names: Vec<String> = fs::read_dir(home.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["settings.json"], "no backup, no skill");
}

#[test]
fn install_writes_skill_settings_and_backup() {
    let home = tempfile::tempdir().unwrap();
    let settings = home.path().join("settings.json");
    let original = serde_json::to_string(&user_settings()).unwrap();
    fs::write(&settings, &original).unwrap();

    let r = install(
        home.path(),
        Path::new(BIN),
        &Taxonomy::embedded_default(),
        None,
    )
    .unwrap();
    assert_eq!(
        r.skill_paths[0],
        home.path().join("skills/plan-atlas/SKILL.md")
    );
    assert!(r.skill_paths.iter().all(|p| p.is_file()));
    assert!(r.settings_changed);
    let backup = r.backup.expect("backup made");
    assert!(
        backup
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("settings.json.bak-")
    );
    assert_eq!(fs::read_to_string(&backup).unwrap(), original);
    let text = fs::read_to_string(&settings).unwrap();
    assert!(text.ends_with("}\n") && text.contains("\n  \"theme\""));
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v, merge_hooks(user_settings(), Path::new(BIN)));
    match r.mcp {
        McpStatus::Manual { command } => {
            assert!(command.contains("mcp add --transport stdio --scope user plan-atlas --"));
            assert!(command.contains(BIN));
        }
        other => panic!("expected Manual, got {other:?}"),
    }

    // Second run: nothing to change, no new backup.
    let r2 = install(
        home.path(),
        Path::new(BIN),
        &Taxonomy::embedded_default(),
        None,
    )
    .unwrap();
    assert!(!r2.settings_changed);
    assert!(r2.backup.is_none());
}

#[test]
fn install_creates_missing_settings() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("claude");
    let r = install(&home, Path::new(BIN), &Taxonomy::embedded_default(), None).unwrap();
    assert!(r.settings_changed);
    assert!(r.backup.is_none());
    let v: Value =
        serde_json::from_str(&fs::read_to_string(home.join("settings.json")).unwrap()).unwrap();
    assert_eq!(v, merge_hooks(json!({}), Path::new(BIN)));
}

#[test]
fn uninstall_removes_only_ours() {
    let home = tempfile::tempdir().unwrap();
    let settings = home.path().join("settings.json");
    fs::write(&settings, serde_json::to_string(&user_settings()).unwrap()).unwrap();
    install(
        home.path(),
        Path::new(BIN),
        &Taxonomy::embedded_default(),
        None,
    )
    .unwrap();
    let skill_dir = home.path().join("skills/plan-atlas");
    assert!(skill_dir.is_dir());

    let r = uninstall(home.path(), None).unwrap();
    assert!(r.settings_changed);
    assert!(r.backup.is_some());
    assert!(!skill_dir.exists());
    let v: Value = serde_json::from_str(&fs::read_to_string(&settings).unwrap()).unwrap();
    assert_eq!(v, user_settings());
    match r.mcp {
        McpStatus::Manual { command } => {
            assert!(command.ends_with("mcp remove --scope user plan-atlas"))
        }
        other => panic!("expected Manual, got {other:?}"),
    }
}

#[test]
fn uninstall_drops_empty_hooks_object() {
    let home = tempfile::tempdir().unwrap();
    let settings = home.path().join("settings.json");
    fs::write(&settings, "{\"theme\":\"dark\"}").unwrap();
    install(
        home.path(),
        Path::new(BIN),
        &Taxonomy::embedded_default(),
        None,
    )
    .unwrap();
    uninstall(home.path(), None).unwrap();
    let v: Value = serde_json::from_str(&fs::read_to_string(&settings).unwrap()).unwrap();
    assert_eq!(v, json!({ "theme": "dark" }));
}

#[test]
fn skill_contains_taxonomy_tags() {
    let tax = Taxonomy::embedded_default();
    let skill = render_skill(SKILL_TEMPLATE, &tax);
    assert!(!skill.contains("{{TAXONOMY}}"));
    assert!(skill.starts_with("---\nname: plan-atlas\n"));
    for (tag, info) in &tax.tags {
        let line = format!("- `{tag}` — {}: {}", info.label_en, info.desc_en);
        assert!(skill.contains(&line), "missing {line}");
    }
    // Grouped in type, domain, tech order.
    let pos = |g: &str| skill.find(&format!("`{g}/")).unwrap();
    assert!(pos("type") < pos("domain") && pos("domain") < pos("tech"));
    for tool in [
        "get_taxonomy",
        "search_plans",
        "create_plan",
        "update_plan",
        "start_task",
        "complete_task",
        "plan-atlas task start",
        "plan-atlas task done",
        "new/",
    ] {
        assert!(skill.contains(tool), "skill should mention {tool}");
    }
}

#[test]
fn skill_covers_plan_mode_repo_plans_and_deferred_tools() {
    let skill = render_skill(SKILL_TEMPLATE, &Taxonomy::embedded_default());
    for tool in [
        "list_plans",
        "search_plans",
        "get_plan",
        "get_taxonomy",
        "create_plan",
        "update_plan",
        "start_task",
        "complete_task",
    ] {
        let full = format!("mcp__plan-atlas__{tool}");
        assert!(skill.contains(&full), "skill should name {full}");
    }
    assert!(skill.contains("ToolSearch"));
    assert!(skill.contains("deferred is not unavailable"));
    assert!(skill.contains("ExitPlanMode"));
    assert!(skill.contains("Plan Atlas is the single store"));
    assert!(skill.contains("Mention the effort in the prompt"));
    assert!(
        !skill.contains("TASK-000"),
        "example must not depend on a missing task"
    );
    assert!(!skill.contains("not in the repo"));
}

const ALL_SKILLS: [&str; 10] = [
    "plan-atlas",
    "atlas-constitution",
    "atlas-specify",
    "atlas-clarify",
    "atlas-plan",
    "atlas-checklist",
    "atlas-tasks",
    "atlas-analyze",
    "atlas-implement",
    "atlas-converge",
];

#[test]
fn install_writes_all_skills() {
    let home = tempfile::tempdir().unwrap();
    let r = install(
        home.path(),
        Path::new(BIN),
        &Taxonomy::embedded_default(),
        None,
    )
    .unwrap();
    let expected: Vec<_> = ALL_SKILLS
        .iter()
        .map(|n| home.path().join("skills").join(n).join("SKILL.md"))
        .collect();
    assert_eq!(r.skill_paths, expected);
    for name in ALL_SKILLS {
        let path = home.path().join("skills").join(name).join("SKILL.md");
        let text = fs::read_to_string(&path).unwrap();
        assert!(
            text.starts_with(&format!("---\nname: {name}\n")),
            "{name}: bad frontmatter"
        );
        assert!(text.contains("\ndescription: "), "{name}: no description");
    }
}

#[test]
fn uninstall_removes_all_skills() {
    let home = tempfile::tempdir().unwrap();
    install(
        home.path(),
        Path::new(BIN),
        &Taxonomy::embedded_default(),
        None,
    )
    .unwrap();
    // A skill that is not ours survives.
    let other = home.path().join("skills/other");
    fs::create_dir_all(&other).unwrap();
    let r = uninstall(home.path(), None).unwrap();
    assert_eq!(r.skill_paths.len(), ALL_SKILLS.len());
    for name in ALL_SKILLS {
        assert!(!home.path().join("skills").join(name).exists(), "{name}");
    }
    assert!(other.is_dir());
}

#[test]
fn orchestrator_has_credits_and_no_repo_copy_rule() {
    let skill = render_skill(SKILL_TEMPLATE, &Taxonomy::embedded_default());
    assert!(skill.contains("github/spec-kit"));
    assert!(skill.contains("obra/superpowers"));
    assert!(skill.contains("## Credits"));
    assert!(!skill.contains("write it there too"));
    assert!(skill.contains("docs/superpowers/"));
    for step in [
        "atlas-specify",
        "atlas-clarify",
        "atlas-plan",
        "atlas-checklist",
        "atlas-tasks",
        "atlas-analyze",
        "atlas-implement",
        "atlas-converge",
        "atlas-constitution",
    ] {
        assert!(skill.contains(step), "orchestrator should name {step}");
    }
}

/// Every `mcp__plan-atlas__<tool>` a skill mentions is a real tool.
#[test]
fn skills_name_only_real_tools() {
    const TOOLS: [&str; 21] = [
        "list_plans",
        "search_plans",
        "get_plan",
        "get_taxonomy",
        "create_plan",
        "update_plan",
        "start_task",
        "complete_task",
        "create_feature",
        "update_spec",
        "set_track",
        "get_feature",
        "get_requirements",
        "get_doc",
        "list_features",
        "write_doc",
        "write_checklist",
        "record_converge",
        "get_constitution",
        "update_constitution",
        "resume",
    ];
    let orchestrator = render_skill(SKILL_TEMPLATE, &Taxonomy::embedded_default());
    let mut texts = vec![("plan-atlas", orchestrator.as_str())];
    texts.extend(STEP_SKILLS.iter().copied());
    assert_eq!(STEP_SKILLS.len(), 9);
    for (name, text) in texts {
        for part in text.split("mcp__plan-atlas__").skip(1) {
            let tool: String = part
                .chars()
                .take_while(|c| c.is_ascii_lowercase() || *c == '_')
                .collect();
            assert!(
                TOOLS.contains(&tool.as_str()),
                "{name}: unknown tool {tool}"
            );
        }
    }
    for tool in TOOLS {
        assert!(
            orchestrator.contains(&format!("mcp__plan-atlas__{tool}")),
            "orchestrator should list {tool}"
        );
    }
}

#[cfg(unix)]
fn fake_claude(dir: &Path, get_exit: i32) -> (std::path::PathBuf, std::path::PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let log = dir.join("claude.log");
    let script = dir.join("claude");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\necho \"$@\" >> '{}'\nif [ \"$2\" = get ]; then echo '  Command: {BIN}'; exit {get_exit}; fi\nexit 0\n",
            log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    (script, log)
}

#[cfg(unix)]
#[test]
fn mcp_registered_when_missing() {
    let dir = tempfile::tempdir().unwrap();
    let (claude, log) = fake_claude(dir.path(), 1);
    let home = dir.path().join("claude-home");
    let r = install(
        &home,
        Path::new(BIN),
        &Taxonomy::embedded_default(),
        Some(&claude),
    )
    .unwrap();
    assert!(matches!(r.mcp, McpStatus::Registered), "{:?}", r.mcp);
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        format!(
            "mcp get plan-atlas\nmcp add --transport stdio --scope user plan-atlas -- {BIN} mcp\n"
        )
    );
}

#[cfg(unix)]
#[test]
fn mcp_already_registered_is_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let (claude, log) = fake_claude(dir.path(), 0);
    let home = dir.path().join("claude-home");
    let r = install(
        &home,
        Path::new(BIN),
        &Taxonomy::embedded_default(),
        Some(&claude),
    )
    .unwrap();
    assert!(matches!(r.mcp, McpStatus::AlreadyRegistered), "{:?}", r.mcp);
    assert_eq!(fs::read_to_string(&log).unwrap(), "mcp get plan-atlas\n");

    let r = uninstall(&home, Some(&claude)).unwrap();
    assert!(matches!(r.mcp, McpStatus::Removed), "{:?}", r.mcp);
    assert!(
        fs::read_to_string(&log)
            .unwrap()
            .ends_with("mcp remove --scope user plan-atlas\n")
    );
}

#[cfg(unix)]
#[test]
fn mcp_add_failure_is_reported_not_fatal() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let claude = dir.path().join("claude");
    fs::write(&claude, "#!/bin/sh\necho boom >&2\nexit 1\n").unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    let home = dir.path().join("claude-home");
    let r = install(
        &home,
        Path::new(BIN),
        &Taxonomy::embedded_default(),
        Some(&claude),
    )
    .unwrap();
    match r.mcp {
        McpStatus::Failed { command, error } => {
            assert!(command.contains("mcp add"));
            assert!(error.contains("boom"));
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    assert!(home.join("settings.json").is_file());
}

fn cli(dir: &Path) -> assert_cmd::Command {
    let mut c = assert_cmd::Command::cargo_bin("plan-atlas").unwrap();
    c.env("CLAUDE_CONFIG_DIR", dir.join("claude"))
        .env("PLAN_ATLAS_HOME", dir.join("atlas"))
        .env("PATH", dir.join("empty-path"));
    c
}

#[test]
fn cli_setup_without_tty_requires_yes() {
    let dir = tempfile::tempdir().unwrap();
    cli(dir.path())
        .arg("setup")
        .write_stdin("")
        .assert()
        .failure()
        .stderr(predicates::str::contains("--yes"));
    assert!(!dir.path().join("claude").exists());
}

#[test]
fn cli_setup_and_uninstall_with_yes() {
    let dir = tempfile::tempdir().unwrap();
    cli(dir.path())
        .args(["setup", "--yes"])
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "mcp add --transport stdio --scope user plan-atlas",
        ));
    assert!(
        dir.path()
            .join("claude/skills/plan-atlas/SKILL.md")
            .is_file()
    );
    let config = fs::read_to_string(dir.path().join("atlas/config.toml")).unwrap();
    assert!(config.contains("setup_done = true"), "{config}");

    cli(dir.path())
        .args(["uninstall-claude", "--yes"])
        .assert()
        .success();
    assert!(!dir.path().join("claude/skills/plan-atlas").exists());
    let v: Value =
        serde_json::from_str(&fs::read_to_string(dir.path().join("claude/settings.json")).unwrap())
            .unwrap();
    assert_eq!(v, json!({}));
}

#[cfg(unix)]
#[test]
fn stale_mcp_registration_is_replaced() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("claude.log");
    let claude = dir.path().join("claude");
    fs::write(
        &claude,
        format!(
            "#!/bin/sh\necho \"$@\" >> '{}'\nif [ \"$2\" = get ]; then echo '  Command: /old/Cellar/plan-atlas/0.1.0/bin/plan-atlas'; echo '  Args: mcp'; fi\nexit 0\n",
            log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    let home = dir.path().join("claude-home");
    let r = install(
        &home,
        Path::new(BIN),
        &Taxonomy::embedded_default(),
        Some(&claude),
    )
    .unwrap();
    assert!(matches!(r.mcp, McpStatus::Updated), "{:?}", r.mcp);
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        format!(
            "mcp get plan-atlas\nmcp remove --scope user plan-atlas\nmcp add --transport stdio --scope user plan-atlas -- {BIN} mcp\n"
        )
    );
}

#[test]
fn setup_does_not_overwrite_invalid_config() {
    let dir = tempfile::tempdir().unwrap();
    let atlas = dir.path().join("atlas");
    fs::create_dir_all(&atlas).unwrap();
    let bad = "port = 7420\nlocale = \"vi\"\nthis is not toml\n";
    fs::write(atlas.join("config.toml"), bad).unwrap();
    cli(dir.path())
        .args(["setup", "--yes"])
        .assert()
        .success()
        .stderr(predicates::str::contains("config.toml"));
    assert_eq!(fs::read_to_string(atlas.join("config.toml")).unwrap(), bad);
    cli(dir.path())
        .args(["uninstall-claude", "--yes"])
        .assert()
        .success();
    assert_eq!(fs::read_to_string(atlas.join("config.toml")).unwrap(), bad);
}

#[test]
fn ephemeral_exe_detection() {
    let temp = Path::new("/tmp");
    for p in [
        "/home/u/.npm/_npx/3f2a/node_modules/plan-atlas/bin/plan-atlas",
        r"C:\Users\u\AppData\Local\npm-cache\_npx\3f2a\node_modules\plan-atlas.exe",
        "/tmp/plan-atlas-xyz/plan-atlas",
    ] {
        assert!(is_ephemeral_exe(Path::new(p), temp), "{p}");
    }
    for p in [
        "/usr/local/bin/plan-atlas",
        "/home/u/.cargo/bin/plan-atlas",
        "/usr/lib/node_modules/plan-atlas/bin/plan-atlas",
        "/opt/homebrew/bin/plan-atlas",
        "/tmpfoo/plan-atlas",
    ] {
        assert!(!is_ephemeral_exe(Path::new(p), temp), "{p}");
    }
}

#[cfg(unix)]
#[test]
fn cli_setup_refuses_binary_in_temp_dir() {
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("plan-atlas");
    fs::copy(assert_cmd::cargo::cargo_bin("plan-atlas"), &copy).unwrap();
    // A test thread that forks while fs::copy holds `copy` open for writing
    // passes that fd to its child until the child execs, and executing
    // `copy` meanwhile fails with ETXTBSY. Retry until those children exec.
    let mut tries = 0;
    let output = loop {
        let spawned = std::process::Command::new(&copy)
            .args(["setup", "--yes"])
            .env("CLAUDE_CONFIG_DIR", dir.path().join("claude"))
            .env("PLAN_ATLAS_HOME", dir.path().join("atlas"))
            .env("PATH", dir.path().join("empty-path"))
            .env("TMPDIR", dir.path())
            .output();
        match spawned {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 50 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            other => break other.unwrap(),
        }
    };
    assert_cmd::assert::OutputAssertExt::assert(output)
        .failure()
        .stderr(predicates::str::contains("npm i -g plan-atlas"));
    assert!(!dir.path().join("claude").exists());
}

#[test]
fn refresh_skills_rewrites_only_when_installed() {
    let tax = Taxonomy::embedded_default();
    // Never installed: nothing is created.
    let home = tempfile::tempdir().unwrap();
    assert!(refresh_skills(home.path(), &tax).unwrap().is_empty());
    assert!(!home.path().join("skills").exists());

    // Installed with an old orchestrator and a missing step skill.
    let home = tempfile::tempdir().unwrap();
    let skills = home.path().join("skills");
    fs::create_dir_all(skills.join("plan-atlas")).unwrap();
    fs::write(skills.join("plan-atlas/SKILL.md"), "old").unwrap();
    let written = refresh_skills(home.path(), &tax).unwrap();
    assert_eq!(written.len(), ALL_SKILLS.len());
    for name in ALL_SKILLS {
        let text = fs::read_to_string(skills.join(name).join("SKILL.md")).unwrap();
        assert!(text.starts_with(&format!("---\nname: {name}\n")), "{name}");
    }
    // Already current: nothing rewritten.
    assert!(refresh_skills(home.path(), &tax).unwrap().is_empty());
}

// --- post-command hooks (spec §8) ---

/// settings.json as `plan-atlas setup` 0.3.x left it: our handler on 4 events.
fn settings_0_3() -> Value {
    let ours =
        || json!([{ "type": "command", "command": format!("\"{BIN}\" hook"), "timeout": 5 }]);
    json!({
        "theme": "dark",
        "hooks": {
            "PreToolUse": [ { "matcher": "*", "hooks": ours() } ],
            "SubagentStart": [ { "hooks": ours() } ],
            "SubagentStop": [ { "hooks": ours() } ],
            "SessionEnd": [ { "hooks": ours() } ],
            "PostToolUse": [
                { "matcher": "Edit", "hooks": [{ "type": "command", "command": "prettier --write" }] }
            ]
        }
    })
}

fn backups(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".bak-"))
        .collect()
}

#[test]
fn merge_adds_six_events_with_bash_matcher_on_post_events() {
    let merged = merge_hooks(json!({}), Path::new(BIN));
    let hooks = merged["hooks"].as_object().unwrap();
    assert_eq!(hooks.len(), 6);
    for ev in EVENTS {
        assert_eq!(
            our_commands(&merged, ev),
            [format!("\"{BIN}\" hook")],
            "{ev}"
        );
    }
    for ev in ["PostToolUse", "PostToolUseFailure"] {
        assert_eq!(merged["hooks"][ev][0]["matcher"], "Bash", "{ev}");
    }
    assert_eq!(merged["hooks"]["PreToolUse"][0]["matcher"], "*");
}

#[test]
fn merge_is_idempotent_with_six_events() {
    let once = merge_hooks(settings_0_3(), Path::new(BIN));
    assert_eq!(once["hooks"].as_object().unwrap().len(), 6);
    assert_eq!(once.clone(), merge_hooks(once, Path::new(BIN)));
}

#[test]
fn refresh_hooks_adds_missing_events_to_a_0_3_install() {
    let home = tempfile::tempdir().unwrap();
    let settings = home.path().join("settings.json");
    fs::write(&settings, serde_json::to_string(&settings_0_3()).unwrap()).unwrap();
    assert!(refresh_hooks(home.path(), Path::new("/elsewhere/plan-atlas")).unwrap());
    let v: Value = serde_json::from_str(&fs::read_to_string(&settings).unwrap()).unwrap();
    assert_eq!(v["hooks"].as_object().unwrap().len(), 6);
    for ev in EVENTS {
        // The installed command is reused, not replaced by the launching binary.
        assert_eq!(our_commands(&v, ev), [format!("\"{BIN}\" hook")], "{ev}");
    }
    assert_eq!(v["hooks"]["PostToolUseFailure"][0]["matcher"], "Bash");
    assert_eq!(backups(home.path()).len(), 1);
}

#[test]
fn refresh_hooks_keeps_other_peoples_hooks() {
    let home = tempfile::tempdir().unwrap();
    let settings = home.path().join("settings.json");
    fs::write(&settings, serde_json::to_string(&settings_0_3()).unwrap()).unwrap();
    refresh_hooks(home.path(), Path::new(BIN)).unwrap();
    let v: Value = serde_json::from_str(&fs::read_to_string(&settings).unwrap()).unwrap();
    let post = v["hooks"]["PostToolUse"].as_array().unwrap();
    assert_eq!(post.len(), 2);
    assert_eq!(post[0], settings_0_3()["hooks"]["PostToolUse"][0]);
    assert_eq!(post[1]["matcher"], "Bash");
    assert_eq!(v["theme"], "dark");
    for ev in ["PreToolUse", "SubagentStart", "SubagentStop", "SessionEnd"] {
        assert_eq!(v["hooks"][ev], settings_0_3()["hooks"][ev], "{ev}");
    }
}

#[test]
fn refresh_hooks_does_nothing_when_we_are_not_installed() {
    let home = tempfile::tempdir().unwrap();
    let settings = home.path().join("settings.json");
    let text = serde_json::to_string_pretty(&user_settings()).unwrap();
    fs::write(&settings, &text).unwrap();
    assert!(!refresh_hooks(home.path(), Path::new(BIN)).unwrap());
    assert_eq!(fs::read_to_string(&settings).unwrap(), text);
    assert!(backups(home.path()).is_empty());
    // No settings.json at all: nothing is created.
    let empty = tempfile::tempdir().unwrap();
    assert!(!refresh_hooks(empty.path(), Path::new(BIN)).unwrap());
    assert!(!empty.path().join("settings.json").exists());
}

#[test]
fn refresh_hooks_does_nothing_when_up_to_date() {
    let home = tempfile::tempdir().unwrap();
    let settings = home.path().join("settings.json");
    let full = merge_hooks(settings_0_3(), Path::new(BIN));
    let text = serde_json::to_string_pretty(&full).unwrap();
    fs::write(&settings, &text).unwrap();
    assert!(!refresh_hooks(home.path(), Path::new(BIN)).unwrap());
    assert_eq!(fs::read_to_string(&settings).unwrap(), text);
    assert!(backups(home.path()).is_empty());
}

#[test]
fn uninstall_removes_all_six_events() {
    let home = tempfile::tempdir().unwrap();
    let settings = home.path().join("settings.json");
    fs::write(&settings, serde_json::to_string(&settings_0_3()).unwrap()).unwrap();
    refresh_hooks(home.path(), Path::new(BIN)).unwrap();
    uninstall(home.path(), None).unwrap();
    let v: Value = serde_json::from_str(&fs::read_to_string(&settings).unwrap()).unwrap();
    for ev in EVENTS {
        assert!(our_commands(&v, ev).is_empty(), "{ev}");
    }
    assert_eq!(
        v,
        json!({ "theme": "dark", "hooks": { "PostToolUse": settings_0_3()["hooks"]["PostToolUse"] } })
    );
}

/// The implement and converge skills teach evidence and the converge gate (spec §10).
#[test]
fn skills_mention_evidence() {
    let text = |name: &str| {
        STEP_SKILLS
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap_or_else(|| panic!("no skill {name}"))
            .1
    };
    let implement = text("atlas-implement");
    assert!(implement.contains("evidence"), "atlas-implement");
    assert!(implement.contains("not piped"), "atlas-implement: no pipes");
    let converge = text("atlas-converge");
    assert!(converge.contains("unverified"), "atlas-converge");
    assert!(converge.contains("open_requirements"), "atlas-converge");
    let orchestrator = render_skill(SKILL_TEMPLATE, &Taxonomy::embedded_default());
    assert!(orchestrator.contains("evidence"), "plan-atlas skill");
    assert_eq!(STEP_SKILLS.len() + 1, 10);
}

fn step_skill(name: &str) -> &'static str {
    STEP_SKILLS
        .iter()
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("no skill {name}"))
        .1
}

/// spec-lineage §3, §7.2, §9: the orchestrator routes every piece of work
/// through one of three paths and resumes before anything else.
#[test]
fn orchestrator_skill_describes_three_paths_and_resume() {
    let skill = render_skill(SKILL_TEMPLATE, &Taxonomy::embedded_default());
    for needle in [
        "kind: \"small\"",
        "fixes",
        "feature_id",
        "mcp__plan-atlas__resume",
        "list_features",
        "refused",
        "instructions",
        "21",
    ] {
        assert!(
            skill.contains(needle),
            "plan-atlas skill should mention {needle}"
        );
    }
    assert!(!skill.contains("Feature or plain plan?"));
    assert!(!skill.contains("without `feature_id`, as described below"));
}

#[test]
fn specify_skill_has_the_small_spec_template() {
    let s = step_skill("atlas-specify");
    for needle in [
        "## Out of scope",
        "kind: \"small\"",
        "## Problem",
        "start_task",
    ] {
        assert!(s.contains(needle), "atlas-specify should mention {needle}");
    }
}

#[test]
fn implement_skill_mentions_handoff_notes() {
    let s = step_skill("atlas-implement");
    assert!(s.contains("docs/handoff-<task-id>.md"), "handoff path");
    assert!(s.contains("task_id"));
    assert!(
        s.contains("from memory"),
        "re-read the requirements before each task"
    );
}

/// Editing a locked spec needs `reason` (spec-lineage §6); converge runs for
/// the feature a finished fix plan fixes.
#[test]
fn skills_that_edit_a_locked_spec_mention_reason() {
    for name in ["atlas-converge", "atlas-checklist", "atlas-analyze"] {
        assert!(step_skill(name).contains("`reason`"), "{name}");
    }
    assert!(step_skill("atlas-converge").contains("fix plan"));
}

/// atlas-implement fetches the summary view, which has no document contents:
/// the analyze check must read analysis.md with get_doc, a tool it loads.
#[test]
fn implement_skill_reads_analysis_with_get_doc() {
    let implement = STEP_SKILLS
        .iter()
        .find(|(n, _)| *n == "atlas-implement")
        .unwrap()
        .1;
    let select = implement
        .lines()
        .find(|l| l.contains("select:"))
        .expect("ToolSearch select line");
    assert!(select.contains("mcp__plan-atlas__get_doc"), "{select}");
    let gate = implement
        .lines()
        .find(|l| l.contains("analysis.md"))
        .expect("analyze check");
    assert!(gate.contains("get_doc"), "{gate}");
}

/// The implement skill and the orchestrator ask for the compact task results,
/// and the implement skill takes the task description from start_task.
#[test]
fn skills_use_summary_task_results() {
    let implement = STEP_SKILLS
        .iter()
        .find(|(n, _)| *n == "atlas-implement")
        .unwrap()
        .1;
    let orchestrator = render_skill(SKILL_TEMPLATE, &Taxonomy::embedded_default());
    for (name, text) in [
        ("atlas-implement", implement),
        ("plan-atlas", orchestrator.as_str()),
    ] {
        for tool in ["start_task", "complete_task"] {
            let line = text
                .lines()
                .find(|l| l.contains(&format!("mcp__plan-atlas__{tool}` (")))
                .unwrap_or_else(|| panic!("{name}: no {tool} line"));
            assert!(line.contains("view: \"summary\""), "{name}: {line}");
        }
    }
    assert!(
        orchestrator.contains("Tools (21,"),
        "orchestrator tool count"
    );
}
