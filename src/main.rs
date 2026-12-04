use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Plan Atlas: one local place to browse, search and track your Claude Code plans.
#[derive(Debug, Parser)]
#[command(name = "plan-atlas", version, about)]
#[command(args_conflicts_with_subcommands = true)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// Options for the default `serve` command
    #[command(flatten)]
    serve: ServeArgs,
}

#[derive(Debug, Clone, clap::Args)]
struct ServeArgs {
    /// Port to listen on (default 7420, falls back up to 7430)
    #[arg(long, env = "PLAN_ATLAS_PORT")]
    port: Option<u16>,
    /// Do not open the browser
    #[arg(long)]
    no_open: bool,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Start the web UI (default when no subcommand is given)
    Serve(ServeArgs),
    /// Run the MCP server over stdio (started by Claude Code)
    Mcp,
    /// Handle a Claude Code hook event (called by Claude Code)
    Hook,
    /// Install the Skills, hooks and MCP server into Claude Code
    Setup {
        /// Do not ask for confirmation
        #[arg(long, short)]
        yes: bool,
    },
    /// Remove everything `setup` added to Claude Code
    UninstallClaude {
        /// Do not ask for confirmation
        #[arg(long, short)]
        yes: bool,
    },
    /// Import plans: from ~/.claude/plans, or from the given files and folders
    Import {
        /// Markdown files or folders (searched recursively for *.md).
        /// Without any, imports ~/.claude/plans.
        paths: Vec<std::path::PathBuf>,
        /// Put the imported plans in this project instead of guessing it
        #[arg(long, short)]
        project: Option<String>,
    },
    /// Where the open work stands and what to do next (for any agent)
    Resume {
        /// Feature id or plan id; without it, lists the open work
        id: Option<String>,
        /// Project; defaults to the current repository's name
        #[arg(long, short)]
        project: Option<String>,
        /// Print the brief as JSON
        #[arg(long)]
        json: bool,
    },
    /// Update task status
    Task {
        #[command(subcommand)]
        action: TaskAction,
    },
}

#[derive(Debug, Subcommand)]
enum TaskAction {
    /// Mark a task as in progress
    Start { plan_id: String, task_id: String },
    /// Mark a task as done, optionally with evidence
    Done {
        plan_id: String,
        task_id: String,
        /// A commit made for this task (repeatable); looked up in the current repository
        #[arg(long = "commit", value_name = "SHA")]
        commits: Vec<String>,
        /// A check command you ran for this task, exactly as run, not piped (repeatable)
        #[arg(long = "check", value_name = "COMMAND")]
        checks: Vec<String>,
        /// A short note for the reader
        #[arg(long)]
        note: Option<String>,
    },
}

fn main() -> ExitCode {
    // `hook` bypasses clap: a parse error would exit 2, which blocks the
    // tool call. Always exit 0 and print nothing.
    if std::env::args_os().nth(1).is_some_and(|a| a == "hook") {
        plan_atlas::events::run_hook(std::io::stdin(), &plan_atlas::config::Paths::resolve());
        return ExitCode::SUCCESS;
    }
    // Still single-threaded: read the local offset now, so evidence written
    // by every command (CLI, MCP, server) is timestamped in local time.
    plan_atlas::feature::init_local_offset();
    let cli = Cli::parse();
    let command = cli.command.unwrap_or(Command::Serve(cli.serve));
    match run(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("plan-atlas: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<(), String> {
    // Stubs: each later task replaces one arm with a real implementation.
    match command {
        Command::Import { paths, project } => run_import(&paths, project.as_deref()),
        Command::Hook => Ok(()), // handled in `main` before parsing
        Command::Mcp => {
            plan_atlas::mcp::run(plan_atlas::config::Paths::resolve()).map_err(|e| format!("{e:#}"))
        }
        Command::Task { action } => run_task(action),
        Command::Resume { id, project, json } => run_resume(id.as_deref(), project, json),
        Command::Setup { yes } => plan_atlas::setup::run_setup(yes),
        Command::UninstallClaude { yes } => plan_atlas::setup::run_uninstall(yes),
        Command::Serve(args) => run_serve(args),
    }
}

fn run_serve(args: ServeArgs) -> Result<(), String> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|e| format!("cannot start runtime: {e}"))?;
    let result = rt.block_on(plan_atlas::launch::run(plan_atlas::launch::ServeOpts {
        port: args.port,
        no_open: args.no_open,
    }));
    // The background scan may still be running; do not wait for it.
    rt.shutdown_timeout(std::time::Duration::from_millis(100));
    result.map_err(|e| format!("{e:#}"))
}

fn run_import(sources: &[std::path::PathBuf], project: Option<&str>) -> Result<(), String> {
    use plan_atlas::import;
    let claude_home =
        plan_atlas::setup::claude_home().ok_or("cannot determine Claude Code config directory")?;
    let paths = plan_atlas::config::Paths::resolve();
    paths.ensure().map_err(|e| e.to_string())?;
    let r = if sources.is_empty() && project.is_none() {
        import::import_claude_plans(&claude_home, &paths)
    } else if sources.is_empty() {
        import::import_paths(&[claude_home.join("plans")], project, &claude_home, &paths)
    } else {
        import::import_paths(sources, project, &claude_home, &paths)
    }
    .map_err(|e| format!("{e:#}"))?;
    for f in &r.failures {
        eprintln!("plan-atlas: import failed for {}: {}", f.source, f.error);
    }
    println!("{}", r.summary());
    if r.failed > 0 {
        return Err(format!("{} file(s) could not be imported", r.failed));
    }
    Ok(())
}

fn run_resume(id: Option<&str>, project: Option<String>, json: bool) -> Result<(), String> {
    use std::sync::Arc;
    let paths = plan_atlas::config::Paths::resolve();
    paths.ensure().map_err(|e| e.to_string())?;
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let project = match project {
        Some(p) => plan_atlas::project::sanitize_project(&p),
        None => plan_atlas::project::project_root_name(&cwd).unwrap_or_else(|| "unsorted".into()),
    };
    let tax = Arc::new(plan_atlas::taxonomy::Taxonomy::load(&paths));
    let store = Arc::new(
        plan_atlas::store::Store::open(&paths.db, tax.clone()).map_err(|e| format!("{e:#}"))?,
    );
    // The brief is derived from the files: bring the index up to date first.
    plan_atlas::index::Indexer::new(paths.clone(), store.clone(), tax)
        .full_scan()
        .map_err(|e| format!("{e:#}"))?;
    let brief = plan_atlas::resume::build_resume(
        &store,
        &paths,
        &project,
        id,
        plan_atlas::resume::repo_cwd(&cwd),
    )
    .map_err(|e| e.to_string())?;
    if json {
        let text = serde_json::to_string_pretty(&brief).map_err(|e| e.to_string())?;
        println!("{text}");
    } else {
        print!("{}", plan_atlas::resume::render_text(&brief));
    }
    Ok(())
}

fn run_task(action: TaskAction) -> Result<(), String> {
    use plan_atlas::evidence::Via;
    use plan_atlas::evidence::ops::{EvidenceInput, complete_task_op};
    use plan_atlas::plan::TaskStatus;
    let paths = plan_atlas::config::Paths::resolve();
    paths.ensure().map_err(|e| e.to_string())?;
    let tax = plan_atlas::taxonomy::Taxonomy::load(&paths);
    let store = plan_atlas::store::Store::open(&paths.db, std::sync::Arc::new(tax.clone()))
        .map_err(|e| format!("{e:#}"))?;
    match action {
        TaskAction::Start { plan_id, task_id } => {
            plan_atlas::ops::set_task_status_op(
                &store,
                &tax,
                &paths,
                &plan_id,
                &task_id,
                TaskStatus::InProgress,
                Via::Cli,
            )
            .map_err(|e| e.to_string())?;
            println!("{task_id} \u{2192} in_progress");
        }
        TaskAction::Done {
            plan_id,
            task_id,
            commits,
            checks,
            note,
        } => {
            let evidence = (!commits.is_empty() || !checks.is_empty() || note.is_some()).then_some(
                EvidenceInput {
                    commits,
                    checks,
                    note,
                },
            );
            let cwd = std::env::current_dir().ok();
            let out = complete_task_op(
                &store,
                &tax,
                &paths,
                &plan_id,
                &task_id,
                evidence,
                Via::Cli,
                cwd.as_deref(),
            )
            .map_err(|e| e.to_string())?;
            let level = serde_json::to_value(out.level)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default();
            println!("{task_id} \u{2192} done ({level})");
            for hint in &out.hints {
                eprintln!("plan-atlas: {hint}");
            }
        }
    }
    Ok(())
}
