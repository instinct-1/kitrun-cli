mod adapters;
mod admin;
mod codex;
mod config;
mod content_index;
mod grok_skills;
mod history;
mod model;
mod run_files;
mod update;

use anyhow::{Context, Result, bail};
use clap::{Arg, ArgAction, Command as Cli, builder::OsStringValueParser};
use model::{HARNESSES, Plan};
use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs,
    os::unix::ffi::OsStringExt,
    os::unix::process::ExitStatusExt,
    path::Path,
    process::{Command, ExitCode, Stdio},
    sync::mpsc,
    time::Duration,
};

fn cli() -> Cli {
    let init = Cli::new("init")
        .about("Create settings and profile directories")
        .arg(
            Arg::new("profiles-dir")
                .long("profiles-dir")
                .value_name("PATH")
                .value_parser(OsStringValueParser::new()),
        );
    let mut cli = Cli::new("kitrun")
        .version(env!("CARGO_PKG_VERSION"))
        .about(env!("CARGO_PKG_DESCRIPTION"))
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(init)
        .subcommand(
            Cli::new("update").about("Install the latest stable Kitrun release from crates.io"),
        );
    for harness in HARNESSES {
        let mut launch = Cli::new(harness)
            .about("Launch the native harness")
            .arg(
                Arg::new("resume")
                    .long("resume")
                    .num_args(0..=1)
                    .value_name("THREAD_ID")
                    .help("Resume by native ID or pick a thread from this worktree"),
            )
            .arg(
                Arg::new("dry-run")
                    .long("dry-run")
                    .action(ArgAction::SetTrue)
                    .help("Print the resolved configuration without fetching credentials"),
            )
            .arg(Arg::new("reset")
                .long("reset")
                .requires("resume")
                .action(ArgAction::Append)
                .value_delimiter(',')
                .value_parser(["skills","hooks","instructions","repo-skills","target","model"])
                .value_name("CATEGORY[,CATEGORY...]")
                .help("Resume using current defaults for these categories; repo-skills restores repository discovery"))
            .after_help("Example: kitrun codex -s 'skill:aws/**/rds*' --dry-run\nPersonal skills and hooks replace their defaults. Repository skills take precedence; instructions add to standing rules.")
            .arg(Arg::new("target").long("target").value_name("NAME"))
            .arg(Arg::new("model").long("model").value_name("NAME"))
            .arg(
                Arg::new("ignore")
                    .long("ignore")
                    .value_parser(["repo-skills"])
                    .value_name("SOURCE"),
            )
            .arg(
                Arg::new("native")
                    .last(true)
                    .num_args(0..)
                    .allow_hyphen_values(true)
                    .value_parser(OsStringValueParser::new())
                    .value_name("HARNESS_ARGS"),
            );
        for (id, short, description) in [
            (
                "skills",
                's',
                "Select skills, profiles, or quoted skill path globs",
            ),
            (
                "hooks",
                'H',
                "Select native hook profiles by name, path, or glob",
            ),
            (
                "instructions",
                'i',
                "Add instruction profiles by name, path, or glob",
            ),
        ] {
            launch = launch.arg(
                Arg::new(id)
                    .long(id)
                    .short(short)
                    .action(ArgAction::Append)
                    .value_name("NAME[,NAME...]")
                    .value_delimiter(',')
                    .help(description),
            );
        }
        cli = cli.subcommand(launch);
    }
    cli
}

fn credentials(plan: &Plan, command: &mut Command) -> Result<()> {
    let mut fetched = BTreeMap::new();
    for (variable, helper) in &plan.credentials {
        let key = (&helper.command, &helper.args);
        if let std::collections::btree_map::Entry::Vacant(e) = fetched.entry(key) {
            let result = Command::new(&helper.command)
                .args(&helper.args)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .with_context(|| format!("Starting {} for {variable}", helper.command.display()))?;
            if !result.status.success() {
                bail!(
                    "Credential helper {} failed for {variable} ({})",
                    helper.command.display(),
                    result.status
                );
            }
            let mut bytes = result.stdout;
            if bytes.last() == Some(&b'\n') {
                bytes.pop();
                if bytes.last() == Some(&b'\r') {
                    bytes.pop();
                }
            }
            if bytes.is_empty() || bytes.contains(&0) {
                bail!(
                    "Credential helper {} returned an invalid value for {variable}",
                    helper.command.display()
                );
            }
            e.insert(OsString::from_vec(bytes));
        }
        command.env(variable, &fetched[&key]);
    }
    Ok(())
}

fn run() -> Result<i32> {
    let args = cli().get_matches();
    let (harness, opts) = args.subcommand().expect("subcommand required");
    if harness == "update" {
        update::explicit()?;
        return Ok(0);
    }
    if harness == "init" {
        config::init(opts.get_one::<OsString>("profiles-dir").map(Path::new))?;
        admin::install()?;
        return Ok(0);
    }
    if !config::settings_path()?.is_file() {
        bail!("Kitrun is not configured. Run 'kitrun init' first.");
    }
    let cwd = env::current_dir()?;
    let dry_run = opts.get_flag("dry-run");
    if !dry_run {
        update::offer();
        history::recover()?;
    }
    let (record, resume_lock) = if opts.contains_id("resume") {
        let id = opts.get_one::<String>("resume").map(String::as_str);
        if dry_run {
            (Some(history::preview_resume(harness, &cwd, id)?), None)
        } else {
            let selected = history::lookup(harness, &cwd, id)?;
            let lock = history::lock(harness, &selected.id)?;
            history::guard_resume(harness, &selected.id)?;
            let record = history::lookup(harness, &cwd, Some(&selected.id))?;
            (Some(record), Some(lock))
        }
    } else {
        (None, None)
    };
    let cwd = record.as_ref().map(|r| r.cwd.as_path()).unwrap_or(&cwd);
    let mut selection = record
        .as_ref()
        .map(|r| r.selection.clone())
        .unwrap_or_default();
    let resets = opts
        .get_many::<String>("reset")
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect::<Vec<_>>();
    for category in &resets {
        match *category {
            "skills" => selection.skills = None,
            "hooks" => selection.hooks = None,
            "instructions" => selection.instructions.clear(),
            "repo-skills" => selection.ignore_repo_skills = false,
            "target" => selection.target = None,
            "model" => selection.model = None,
            _ => unreachable!("categories validated by clap"),
        }
    }
    let list = |id| {
        opts.get_many::<String>(id)
            .map(|values| values.cloned().collect::<Vec<_>>())
    };
    if let Some(values) = list("skills") {
        selection.skills = Some(values);
    }
    if let Some(values) = list("hooks") {
        selection.hooks = Some(values);
    }
    if let Some(values) = list("instructions") {
        selection.instructions = values;
    }
    if opts.contains_id("ignore") {
        selection.ignore_repo_skills = true;
    }
    if let Some(name) = opts.get_one::<String>("target") {
        selection.target = Some(name.clone());
    }
    if let Some(name) = opts.get_one::<String>("model") {
        selection.model = Some(name.clone());
    }
    let mut plan = config::resolve(harness, cwd, &selection)?;
    if harness == "codex"
        && let (Some(record), Some(target), Some(provider)) =
            (&record, &plan.target, &plan.provider)
    {
        history::check_codex_provider(&record.id, target, provider)?;
    }
    adapters::validate(&plan, record.as_ref().map(|r| r.id.as_str()))?;
    if dry_run {
        let mut preview = serde_json::to_value(&plan)?;
        // Native arguments can contain prompt text, tokens and vendor-specific
        // settings. Report their presence without logging or persisting them.
        preview["nativeArgumentsPresent"] = opts.contains_id("native").into();
        if opts.contains_id("native") {
            preview["nativeArgumentNotice"] = "Native arguments can override the Kitrun selections shown here and are not saved for resume.".into();
        }
        let saved = record.as_ref().map(|r| &r.selection);
        let source = |key, remembered, configured| {
            if opts.contains_id(key) {
                "flag"
            } else if remembered && !resets.contains(&key) {
                "saved-selection"
            } else if configured {
                "settings"
            } else {
                "native"
            }
        };
        preview["sources"] = serde_json::json!({
            "skills": source("skills", saved.is_some_and(|s| s.skills.is_some()), plan.selection.skills.is_some()),
            "hooks": source("hooks", saved.is_some_and(|s| s.hooks.is_some()), plan.manage_hooks),
            "target": source("target", saved.is_some_and(|s| s.target.is_some()), plan.target.is_some()),
            "model": source("model", saved.is_some_and(|s| s.model.is_some()), plan.model_id.is_some()),
        });
        if harness == "codex" {
            preview["inheritedFiles"] = codex::inherited_files(&plan)?;
        }
        if harness == "codex"
            && plan.model_id.is_none()
            && let Some(path) = &plan.base_config
        {
            let config = fs::read_to_string(path)?.parse::<toml_edit::DocumentMut>()?;
            if let Some(model) = config.get("model").and_then(|v| v.as_str()) {
                preview["modelId"] = serde_json::json!(model);
            }
        }
        println!("{}", serde_json::to_string_pretty(&preview)?);
        return Ok(0);
    }
    let run_files = run_files::RunFiles::create(harness)?;
    let run = run_files.path();
    admin::stage(&mut plan, run)?;
    let mut monitor = if record.is_none() {
        Some(history::Monitor::new(
            harness,
            cwd,
            plan.selection.clone(),
            run,
        )?)
    } else {
        None
    };
    let mut command = Command::new(harness);
    command
        .current_dir(cwd)
        .env("KITRUN_SETTINGS", &plan.settings_path)
        .env("KITRUN_AGENT_SESSION", "1")
        .env("KITRUN_SKILLS_DIR", &plan.skills_dir)
        .env("KITRUN_PROFILES_DIR", &plan.profiles_dir);
    let mut native_args = opts
        .get_many::<OsString>("native")
        .into_iter()
        .flatten()
        .peekable();
    // OpenCode defines the session flag on both the TUI and its run subcommand.
    if harness == "opencode"
        && native_args
            .peek()
            .is_some_and(|arg| arg.as_os_str() == "run")
    {
        command.arg(native_args.next().unwrap());
    }
    let resume = record.as_ref().map(|r| r.id.as_str());
    if harness == "codex" {
        codex::prepare(&mut command, &plan, run)?;
        if let Some(id) = resume {
            if native_args
                .peek()
                .is_some_and(|arg| arg.as_os_str() == "exec")
            {
                command.arg(native_args.next().unwrap());
            }
            command.args(["resume", id]);
            let native_model = native_args
                .clone()
                .take_while(|arg| arg.as_os_str() != "--")
                .any(|arg| {
                    let text = arg.to_string_lossy();
                    text == "--model"
                        || text.starts_with("--model=")
                        || (text.starts_with("-m") && !text.starts_with("--"))
                });
            if !native_model && let Some(model) = &plan.model_id {
                command.args(["--model", model]);
            }
        }
    } else {
        adapters::prepare(
            &mut command,
            &plan,
            run,
            resume,
            monitor.as_ref().and_then(history::Monitor::new_id),
        )?;
    }
    let unmanaged_grok_leader = harness == "grok"
        && run.join("grok-home").is_dir()
        && native_args.clone().any(|arg| {
            let arg = arg.to_string_lossy();
            arg == "--leader-socket" || arg.starts_with("--leader-socket=")
        });
    command.args(native_args);
    credentials(&plan, &mut command)?;
    if let Some(record) = record.clone() {
        // A cleared selector stays inherited on later resumes. The resolved
        // plan also contains today's defaults, which would freeze them.
        let mut saved = if record.managed {
            selection.clone()
        } else {
            plan.selection.clone()
        };
        if !record.managed {
            for category in &resets {
                match *category {
                    "skills" => saved.skills = selection.skills.clone(),
                    "hooks" => saved.hooks = selection.hooks.clone(),
                    "instructions" => saved.instructions = selection.instructions.clone(),
                    "repo-skills" => saved.ignore_repo_skills = selection.ignore_repo_skills,
                    "target" => saved.target = selection.target.clone(),
                    "model" => saved.model = selection.model.clone(),
                    _ => unreachable!(),
                }
            }
        }
        monitor = Some(history::Monitor::resume(
            record,
            saved,
            resume_lock.expect("resume lock"),
            run,
        ));
    }
    let mut monitor = monitor.expect("history monitor");
    monitor.stage()?;
    if let Err(error) = run_files.attach(&mut command, unmanaged_grok_leader) {
        run_files.spawn_failed();
        monitor.finish();
        return Err(error);
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            run_files.spawn_failed();
            monitor.finish();
            return Err(error).with_context(|| format!("Starting {harness} in {}", cwd.display()));
        }
    };
    drop(command);
    let (exited, status) = mpsc::sync_channel(1);
    let mut history_warning = None;
    let status = std::thread::scope(|scope| -> Result<_> {
        scope.spawn(move || {
            let _ = exited.send(child.wait());
        });
        let mut delay = Duration::from_millis(100);
        loop {
            match monitor.poll(false) {
                Ok(true) => {
                    history_warning = None;
                    break Ok(status.recv()??);
                }
                Ok(false) => history_warning = None,
                Err(error) => history_warning = Some(error),
            }
            match status.recv_timeout(delay) {
                Ok(result) => {
                    let status = result?;
                    match monitor.poll(status.success()) {
                        Ok(true) => history_warning = None,
                        Ok(false) if status.success() => {
                            eprintln!("Kitrun did not observe an eligible native conversation.");
                        }
                        Ok(false) => {}
                        Err(error) => history_warning = Some(error),
                    }
                    break Ok(status);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    delay = (delay * 2).min(Duration::from_secs(2));
                }
                Err(error) => return Err(error.into()),
            }
        }
    })?;
    run_files.child_exited();
    if let Some(err) = history_warning {
        eprintln!("Could not record session metadata: {err:#}");
    } else {
        monitor.finish();
    }
    Ok(status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or(1)))
}
fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code as u8),
        Err(err) => {
            eprintln!("kitrun: {err:#}");
            ExitCode::FAILURE
        }
    }
}
