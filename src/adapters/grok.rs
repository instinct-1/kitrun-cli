use super::{copy_skill, hooks, instructions, private_file, toml_table};
use crate::model::Plan;
use anyhow::{Context, Result, bail};
use serde_json::json;
use std::{
    env, fs,
    os::unix::fs::symlink,
    path::{Component, Path, PathBuf},
    process::Command,
};
use toml_edit::{Array, DocumentMut, Item, value};

pub(super) fn prepare(
    command: &mut Command,
    plan: &Plan,
    run_dir: &Path,
    resume_id: Option<&str>,
    new_id: Option<&str>,
) -> Result<()> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .context("HOME is unset")?;
    let native = crate::config::grok_home()?;
    let alternate = plan
        .base_config
        .as_ref()
        .is_some_and(|p| *p != native.join("config.toml"));
    let custom_provider = plan
        .provider
        .as_deref()
        .filter(|p| !matches!(*p, "xai" | "grok"));
    let mut config = launch_config(plan, custom_provider)?;
    let selected = plan.manage_hooks.then(|| hooks(plan)).transpose()?;
    let vendor_switches = if plan.manage_hooks {
        vendor_hook_switches(&config, &native, &home, &plan.cwd)?
    } else {
        Vec::new()
    };
    if alternate || plan.manage_skills || plan.manage_hooks || custom_provider.is_some() {
        let dir = run_dir.join("grok-home");
        fs::create_dir(&dir)?;
        fs::create_dir_all(native.join("sessions"))?;
        symlink(native.join("sessions"), dir.join("sessions"))?;
        if env::var_os("GROK_AUTH_PATH").is_none() {
            command.env("GROK_AUTH_PATH", native.join("auth.json"));
        }
        command.env("GROK_HOME", &dir);
        // A running default leader can serve an earlier launch's config. Derive
        // its socket from this private home instead of an inherited override.
        command.env_remove("GROK_LEADER_SOCKET");
        for file in [
            "AGENTS.md",
            "GROK.md",
            "trusted_folders.toml",
            "sandbox.toml",
            "managed_config.toml",
            "managed_config.sig.json",
            "requirements.toml",
            "requirements.toml.managed",
            "requirements.sig.json",
            "team_hooks.json",
            "team_hooks.sig.json",
            "disabled-hooks",
            "agent_id",
            "relocations",
        ] {
            let source = native.join(file);
            if source.is_file() {
                private_file(&dir.join(file), &fs::read(source)?)?;
            }
        }
        for directory in [
            "agents",
            "installed-plugins",
            "mcp",
            "plugins",
            "marketplace-cache",
        ] {
            let source = native.join(directory);
            if source.is_dir() {
                symlink(source, dir.join(directory))?;
            }
        }
        if let Some(selected) = selected {
            config.remove("hooks");
            if !selected.is_empty() {
                fs::create_dir(dir.join("hooks"))?;
                private_file(
                    &dir.join("hooks/kitrun.json"),
                    &serde_json::to_vec(&json!({ "hooks": selected }))?,
                )?;
            }
            for switch in vendor_switches {
                command.env(switch, "false");
            }
        } else {
            let hooks = native.join("hooks");
            if hooks.is_dir() {
                fs::create_dir(dir.join("hooks"))?;
                for entry in fs::read_dir(hooks)? {
                    let entry = entry?;
                    if entry.path().is_file() {
                        private_file(
                            &dir.join("hooks").join(entry.file_name()),
                            &fs::read(entry.path())?,
                        )?;
                    }
                }
            }
            let registry = native.join("hooks-paths");
            if registry.is_file() {
                private_file(&dir.join("hooks-paths"), &fs::read(registry)?)?;
            }
        }
        if plan.manage_skills {
            let mut paths = selected_skill_paths(&config, plan, &home)?;
            let mut ignore = config
                .get("skills")
                .and_then(|table| table.get("ignore"))
                .and_then(|item| item.as_array())
                .cloned()
                .unwrap_or_default();
            if plan.selection.skills.is_some() {
                for vendor in [".agents", ".claude", ".cursor", ".codex"] {
                    for folder in ["commands", "skills"] {
                        ignore.push(home.join(vendor).join(folder).to_string_lossy().as_ref());
                    }
                }
            }
            if plan.selection.ignore_repo_skills {
                let root = plan
                    .cwd
                    .ancestors()
                    .find(|p| p.join(".git").exists())
                    .unwrap_or(&plan.cwd);
                for ancestor in plan.cwd.ancestors().take_while(|p| p.starts_with(root)) {
                    for vendor in [".agents", ".claude", ".cursor", ".grok", ".codex"] {
                        for folder in ["commands", "skills"] {
                            ignore.push(
                                ancestor
                                    .join(vendor)
                                    .join(folder)
                                    .to_string_lossy()
                                    .as_ref(),
                            );
                        }
                    }
                }
            }
            for skill in &plan.shadowed_skills {
                ignore.push(skill.path.to_string_lossy().as_ref());
            }
            let stage = dir.join("kitrun-skills");
            for skill in plan.skills.iter().filter(|s| s.origin != "repository") {
                copy_skill(skill, &stage)?;
            }
            if stage.is_dir() {
                paths.push(stage.to_string_lossy().as_ref());
            }
            if plan.selection.skills.is_none() {
                for folder in ["skills", "commands"] {
                    let source = native.join(folder);
                    if source.is_dir() {
                        symlink(source, dir.join(folder))?;
                    }
                }
            }
            let skills = toml_table(&mut config["skills"], "skills")?;
            skills.insert("paths", value(paths));
            skills.insert("ignore", value(ignore));
        } else {
            for folder in ["skills", "commands"] {
                let source = native.join(folder);
                if source.is_dir() {
                    symlink(source, dir.join(folder))?;
                }
            }
        }
        private_file(&dir.join("config.toml"), config.to_string().as_bytes())?;
    }
    if let Some(model) = &plan.model_id {
        command.args(["--model", model]);
    }
    apply_instructions(command, &native, plan, run_dir, resume_id)?;
    if let Some(id) = resume_id {
        command.args(["--resume", id]);
    } else if let Some(id) = new_id {
        command.args(["--session-id", id]);
    }
    Ok(())
}

fn selected_skill_paths(config: &DocumentMut, plan: &Plan, home: &Path) -> Result<Array> {
    let mut result = Array::new();
    let Some(paths) = config
        .get("skills")
        .and_then(|v| v.get("paths"))
        .and_then(|v| v.as_array())
    else {
        return Ok(result);
    };
    let cwd = plan.cwd.canonicalize()?;
    let root = crate::history::worktree(&cwd)?;
    for item in paths {
        let path = item.as_str().context("Grok skill paths must be strings")?;
        let expanded = if path == "~" {
            home.to_path_buf()
        } else if let Some(rest) = path.strip_prefix("~/") {
            home.join(rest)
        } else {
            PathBuf::from(path)
        };
        let absolute = if expanded.is_absolute() {
            expanded
        } else {
            cwd.join(expanded)
        };
        let resolved = resolve_skill_path(&absolute)?;
        let repository = resolved.starts_with(&root);
        if (repository && !plan.selection.ignore_repo_skills)
            || (!repository && plan.selection.skills.is_none())
        {
            result.push(path);
        }
    }
    Ok(result)
}

fn resolve_skill_path(path: &Path) -> Result<PathBuf> {
    match path.canonicalize() {
        Ok(resolved) => return Ok(resolved),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(error)
                .with_context(|| format!("Resolving Grok skill path {}", path.display()));
        }
    }
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    let mut existing = normalized.as_path();
    while !existing.exists() {
        existing = existing
            .parent()
            .context("Grok skill path has no existing ancestor")?;
    }
    Ok(existing
        .canonicalize()?
        .join(normalized.strip_prefix(existing)?))
}

pub(super) fn validate(plan: &Plan, resume_id: Option<&str>) -> Result<()> {
    let provider = plan
        .provider
        .as_deref()
        .filter(|p| !matches!(*p, "xai" | "grok"));
    let config = launch_config(plan, provider)?;
    let native = crate::config::grok_home()?;
    if plan.manage_skills {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .context("HOME is unset")?;
        selected_skill_paths(&config, plan, &home)?;
    }
    if plan.manage_hooks {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .context("HOME is unset")?;
        vendor_hook_switches(&config, &native, &home, &plan.cwd)?;
        hooks(plan)?;
    }
    launch_instructions(&native, plan, resume_id)?;
    Ok(())
}

fn vendor_hook_switches(
    config: &DocumentMut,
    native: &Path,
    home: &Path,
    cwd: &Path,
) -> Result<Vec<&'static str>> {
    let cwd = cwd.canonicalize()?;
    let root = crate::history::worktree(&cwd)?;
    let mut switches = Vec::new();
    for (vendor, switch, paths) in [
        (
            "Claude",
            "GROK_CLAUDE_HOOKS_ENABLED",
            &[".claude/settings.json", ".claude/settings.local.json"][..],
        ),
        (
            "Cursor",
            "GROK_CURSOR_HOOKS_ENABLED",
            &[".cursor/hooks.json"][..],
        ),
    ] {
        if !paths.iter().any(|path| has_hooks(&home.join(path)))
            || !vendor_hooks_enabled(config, native, &vendor.to_ascii_lowercase(), switch)?
        {
            continue;
        }
        for ancestor in cwd.ancestors().take_while(|p| p.starts_with(&root)) {
            if paths.iter().any(|path| has_hooks(&ancestor.join(path))) {
                bail!(
                    "Grok cannot replace personal {vendor} hooks while preserving repository {vendor} hooks"
                );
            }
        }
        switches.push(switch);
    }
    Ok(switches)
}

fn vendor_hooks_enabled(
    config: &DocumentMut,
    native: &Path,
    vendor: &str,
    switch: &str,
) -> Result<bool> {
    if let Ok(value) = env::var(switch) {
        match value.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "on" | "yes" | "enabled" => return Ok(true),
            "false" | "0" | "off" | "no" | "disabled" => return Ok(false),
            _ => {}
        }
    }
    let setting = |doc: &DocumentMut| doc.get("compat")?.get(vendor)?.get("hooks")?.as_bool();
    let file_setting = |path: &Path| -> Result<Option<bool>> {
        let contents = match fs::read_to_string(path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error).with_context(|| format!("reading {}", path.display())),
        };
        let doc = contents
            .parse()
            .with_context(|| format!("parsing {}", path.display()))?;
        Ok(setting(&doc))
    };
    let system = Path::new("/etc/grok");
    for dir in [system, native] {
        if let Some(enabled) = file_setting(&dir.join("requirements.toml"))? {
            return Ok(enabled);
        }
    }
    if let Some(enabled) = setting(config) {
        return Ok(enabled);
    }
    for dir in [native, system] {
        if let Some(enabled) = file_setting(&dir.join("managed_config.toml"))? {
            return Ok(enabled);
        }
    }
    Ok(true)
}

fn launch_config(plan: &Plan, custom_provider: Option<&str>) -> Result<DocumentMut> {
    if let Some(region) = &plan.region {
        bail!(
            "Grok target regions must be configured in the native provider endpoint (got {region})"
        );
    }
    let mut config = match &plan.base_config {
        Some(path) => fs::read_to_string(path)?
            .parse::<DocumentMut>()
            .with_context(|| format!("parsing Grok base configuration {}", path.display()))?,
        None => DocumentMut::new(),
    };
    if plan.manage_skills {
        toml_table(&mut config["skills"], "skills")?;
    }
    if let Some(provider) = custom_provider {
        let model = plan
            .model_id
            .as_deref()
            .context("custom Grok provider requires a model")?;
        if config
            .get("model_providers")
            .and_then(|table| table.get(provider))
            .and_then(Item::as_table_like)
            .is_none()
        {
            bail!("Grok provider {provider} is missing from [model_providers] in the base config");
        }
        let models = toml_table(&mut config["model"], "model")?;
        let model_config = toml_table(models.entry(model).or_insert(Item::None), "model entry")?;
        model_config.insert("model", value(model));
        model_config.insert("model_provider", value(provider));
        if plan.credentials.len() == 1 {
            let variable = plan.credentials.keys().next().unwrap();
            model_config.insert("env_key", value(variable));
        }
    }
    Ok(config)
}

fn has_hooks(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    crate::config::read_json::<serde_json::Value>(path)
        .map(|value| match value.get("hooks") {
            None | Some(serde_json::Value::Null) => false,
            Some(serde_json::Value::Object(events)) => events.values().any(|event| match event {
                serde_json::Value::Array(entries) => !entries.is_empty(),
                _ => true,
            }),
            Some(serde_json::Value::Array(entries)) => !entries.is_empty(),
            Some(_) => true,
        })
        .unwrap_or(true)
}

const INSTRUCTIONS_START: &str = "<!-- kitrun:instructions:start -->";
const INSTRUCTIONS_END: &str = "<!-- kitrun:instructions:end -->";

fn apply_instructions(
    command: &mut Command,
    native: &Path,
    plan: &Plan,
    run_dir: &Path,
    resume_id: Option<&str>,
) -> Result<()> {
    let (rules, prompt) = launch_instructions(native, plan, resume_id)?;
    if let Some(rules) = rules.filter(|rules| !rules.is_empty()) {
        command.args(["--rules", &rules]);
    }
    let Some(prompt) = prompt else {
        return Ok(());
    };
    let path = run_dir.join("grok-system-prompt.txt");
    private_file(&path, prompt.as_bytes())?;
    command.arg("--system-prompt-file").arg(path);
    Ok(())
}

fn launch_instructions(
    native: &Path,
    plan: &Plan,
    resume_id: Option<&str>,
) -> Result<(Option<String>, Option<String>)> {
    let mut text = instructions(plan)?;
    // Grok retains the initial skill listing in the conversation. Supply the
    // current selection separately while preserving those historical messages.
    if resume_id.is_some() && plan.manage_skills {
        text.push_str(
            "\n\nCurrent session skills (this selection replaces earlier skill listings):\n",
        );
        for skill in &plan.skills {
            let path = skill.path.join("SKILL.md");
            let manifest = fs::read_to_string(&path)
                .with_context(|| format!("reading Grok skill {}", path.display()))?;
            text.push_str(&format!("\n{}: {}\n", skill.name, path.display()));
            let mut lines = manifest.lines();
            if lines.next().is_some_and(|line| line.trim() == "---") {
                for line in lines.map_while(|line| (line.trim() != "---").then_some(line)) {
                    text.push_str(line);
                    text.push('\n');
                }
            }
        }
    }
    if !text.is_empty() {
        text = format!(
            "{INSTRUCTIONS_START}\n{}\n{INSTRUCTIONS_END}",
            text.trim_end()
        );
    }
    let Some(id) = resume_id else {
        return Ok((Some(text), None));
    };
    let snapshot = crate::history::grok_session_dir(&native.join("sessions"), id)?
        .map(|session| session.join("system_prompt.txt"))
        .filter(|path| path.is_file());
    let Some(snapshot) = snapshot else {
        if !text.is_empty() {
            bail!("cannot refresh Grok instructions for {id}: native system prompt is missing");
        }
        return Ok((None, None));
    };
    // Grok reloads the saved system prompt on resume in preference to --rules.
    // Its native prompt-file override preserves the conversation, and this copy
    // changes only the delimiters Kitrun originally added.
    let mut prompt = fs::read_to_string(&snapshot)
        .with_context(|| format!("reading Grok system prompt {}", snapshot.display()))?;
    if let Some(start) = prompt.find(INSTRUCTIONS_START) {
        let end = prompt
            .rfind(INSTRUCTIONS_END)
            .filter(|end| *end >= start)
            .context("Grok system prompt is missing the end of its Kitrun instruction block")?;
        prompt.replace_range(start..end + INSTRUCTIONS_END.len(), &text);
    } else if text.is_empty() {
        return Ok((None, None));
    } else {
        prompt.push_str(&format!("\n\n<human_rules>\n{text}\n</human_rules>"));
    }
    Ok((None, Some(prompt)))
}
