use super::{link_skills, write_private};
use crate::{
    config::{home, opencode_home},
    model::Plan,
};
use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use std::{
    env, fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
};

pub(super) fn prepare(
    command: &mut Command,
    plan: &Plan,
    run_dir: &Path,
    resume_id: Option<&str>,
    new_id: Option<&str>,
) -> Result<()> {
    command.arg("--standalone");
    if let Some(id) = resume_id.or(new_id) {
        command.args(["--session", id]);
    }

    let manage_skills = plan.manage_skills || plan.selection.ignore_repo_skills;
    let overlay = launch_overlay(command, plan, manage_skills)?;
    if let Some((native, config, project_dirs)) = launch_config(plan, manage_skills)? {
        let isolated = run_dir.join("opencode-config");
        fs::create_dir(&isolated)?;
        stage_global(&native, &isolated, plan.manage_hooks, manage_skills)?;
        if plan.manage_hooks {
            stage_selected_hooks(plan, &isolated)?;
        }
        if manage_skills {
            // OpenCode's .agents discovery has no independent opt-out. Disable
            // project discovery and stage the same project config without skill sources.
            for dir in project_dirs {
                stage_project_assets(&dir, &isolated)?;
            }
            command.env("OPENCODE_CONFIG_PROJECT_DISABLE", "1");
            command.env("OPENCODE_DISABLE_CLAUDE_CODE_SKILLS", "1");
            let real_home = env::var_os("OPENCODE_TEST_HOME")
                .map(PathBuf::from)
                .unwrap_or(home()?);
            let isolated_home = run_dir.join("opencode-home");
            fs::create_dir(&isolated_home)?;
            // Preserve native global instructions while removing automatic skill discovery.
            fs::create_dir(isolated_home.join(".claude"))?;
            for file in ["AGENTS.md", ".claude/CLAUDE.md"] {
                let source = real_home.join(file);
                if source.is_file() {
                    symlink(source, isolated_home.join(file))?;
                }
            }
            command.env("OPENCODE_TEST_HOME", isolated_home);
            link_skills(&isolated.join("skills"), &plan.skills)?;
        }
        if plan.target.is_some() {
            stage_session_model(&isolated, plan, resume_id)?;
        }
        let file = isolated.join("opencode.json");
        write_private(&file, &serde_json::to_string(&config)?)?;
        command.env("OPENCODE_CONFIG_DIR", &isolated);
        command.env_remove("OPENCODE_CONFIG");
    }

    if let Some(overlay) = overlay {
        command.env("OPENCODE_CONFIG_CONTENT", serde_json::to_string(&overlay)?);
    }
    Ok(())
}

pub(super) fn validate(plan: &Plan) -> Result<()> {
    let manage_skills = plan.manage_skills || plan.selection.ignore_repo_skills;
    launch_config(plan, manage_skills)?;
    launch_overlay(&mut Command::new("opencode"), plan, manage_skills)?;
    if plan.manage_hooks {
        selected_hooks(plan)?;
    }
    Ok(())
}

fn launch_config(
    plan: &Plan,
    manage_skills: bool,
) -> Result<Option<(PathBuf, Value, Vec<PathBuf>)>> {
    let native = opencode_home()?;
    let base = plan.base_config.as_deref();
    let native_override = env::var_os("OPENCODE_CONFIG")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from);
    let discovered = native_override
        .iter()
        .cloned()
        .chain(["opencode.jsonc", "opencode.json", "config.json"].map(|name| native.join(name)))
        .find(|path| path.is_file());
    let alternate = base.is_some_and(|file| discovered.as_deref() != Some(file));
    let isolated = alternate || plan.manage_hooks || manage_skills || plan.target.is_some();
    let mut config = Value::Object(Map::new());
    if !alternate {
        for file in ["config.json", "opencode.json", "opencode.jsonc"] {
            let path = native.join(file);
            if path.is_file() {
                merge(
                    &mut config,
                    read_config(&path, plan.manage_hooks, manage_skills)?,
                );
            }
        }
    }
    if let Some(file) = if alternate {
        base
    } else {
        native_override.as_deref()
    } {
        merge(
            &mut config,
            read_config(file, plan.manage_hooks, manage_skills)?,
        );
    }
    let mut dirs = Vec::new();
    if !disabled(
        "OPENCODE_CONFIG_PROJECT_DISABLE",
        "OPENCODE_DISABLE_PROJECT_CONFIG",
    ) {
        dirs = project_dirs(&plan.cwd);
        for dir in &dirs {
            for file in [
                "opencode.json",
                "opencode.jsonc",
                ".opencode/opencode.json",
                ".opencode/opencode.jsonc",
            ] {
                let path = dir.join(file);
                if path.is_file() {
                    let content = read_config(&path, false, manage_skills)?;
                    if manage_skills {
                        merge(&mut config, content);
                    }
                }
            }
        }
    }
    Ok(isolated.then_some((native, config, dirs)))
}

fn launch_overlay(
    command: &mut Command,
    plan: &Plan,
    manage_skills: bool,
) -> Result<Option<Value>> {
    let mut overlay = match env::var("OPENCODE_CONFIG_CONTENT") {
        Ok(raw) => parse_config(&raw, "OPENCODE_CONFIG_CONTENT")?,
        Err(env::VarError::NotPresent) => Value::Object(Map::new()),
        Err(error) => return Err(error).context("reading OPENCODE_CONFIG_CONTENT"),
    };
    let mut changed = manage_skills || plan.manage_hooks;
    if manage_skills {
        overlay.as_object_mut().unwrap().remove("skills");
    }
    if plan.manage_hooks {
        overlay.as_object_mut().unwrap().remove("plugin");
        overlay.as_object_mut().unwrap().remove("plugins");
    }
    if !plan.instructions.is_empty() {
        let items = overlay
            .as_object_mut()
            .unwrap()
            .entry("instructions")
            .or_insert_with(|| json!([]));
        let items = items
            .as_array_mut()
            .context("OpenCode instructions must be an array")?;
        for source in &plan.instructions {
            let path = fs::canonicalize(&source.path)
                .with_context(|| format!("resolving instruction {}", source.path.display()))?;
            items.push(json!(path));
        }
        changed = true;
    }
    if plan.target.is_some() {
        target(command, plan, &mut overlay)?;
        changed = true;
    }
    Ok(changed.then_some(overlay))
}

fn disabled(current: &str, legacy: &str) -> bool {
    env::var(current)
        .or_else(|_| env::var(legacy))
        .is_ok_and(|value| matches!(value.to_ascii_lowercase().as_str(), "true" | "1"))
}

fn parse_config(raw: &str, source: &str) -> Result<Value> {
    let value = jsonc_parser::parse_to_serde_value(raw, &Default::default())
        .with_context(|| format!("parsing OpenCode config {source}"))?;
    match value {
        Some(Value::Object(object)) => Ok(Value::Object(object)),
        _ => bail!("OpenCode config {source} must contain a JSON object"),
    }
}

fn read_config(path: &Path, manage_hooks: bool, manage_skills: bool) -> Result<Value> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut config = parse_config(&text, &path.display().to_string())?;
    let object = config.as_object_mut().unwrap();
    if manage_hooks {
        object.remove("plugin");
        object.remove("plugins");
    } else {
        let parent = path
            .parent()
            .context("OpenCode configuration has no parent directory")?;
        for key in ["plugin", "plugins"] {
            if let Some(plugins) = object.get_mut(key).and_then(Value::as_array_mut) {
                for plugin in plugins {
                    let package = match plugin {
                        Value::Array(pair) => pair.first_mut(),
                        Value::Object(map) => map.get_mut("package"),
                        _ => Some(plugin),
                    };
                    if let Some(package) = package
                        && let Some(spec) = package
                            .as_str()
                            .filter(|spec| spec.starts_with("./") || spec.starts_with("../"))
                    {
                        *package = json!(file_url(&parent.join(spec))?);
                    }
                }
            }
        }
    }
    if manage_skills {
        object.remove("skills");
    }
    Ok(config)
}

fn stage_global(
    native: &Path,
    isolated: &Path,
    manage_hooks: bool,
    manage_skills: bool,
) -> Result<()> {
    if native.is_dir() {
        for item in fs::read_dir(native)? {
            let item = item?;
            let name = item.file_name();
            match name.to_str() {
                Some("config.json" | "opencode.json" | "opencode.jsonc") => continue,
                Some("plugin" | "plugins") if manage_hooks => continue,
                Some("skill" | "skills") if manage_skills => continue,
                Some("project") if manage_skills => continue,
                _ => {}
            }
            let destination = isolated.join(name);
            if item.path().is_dir() {
                symlink(item.path(), destination)?;
            } else if item.path().is_file() {
                fs::copy(item.path(), destination)?;
            }
        }
    }
    Ok(())
}

fn project_dirs(cwd: &Path) -> Vec<PathBuf> {
    let root = cwd.ancestors().find(|dir| dir.join(".git").exists());
    let mut dirs = cwd
        .ancestors()
        .take_while(|dir| root.is_none_or(|root| dir.starts_with(root)))
        .collect::<Vec<_>>();
    dirs.reverse();
    dirs.into_iter().map(Path::to_path_buf).collect()
}

fn stage_project_assets(dir: &Path, isolated: &Path) -> Result<()> {
    let project = dir.join(".opencode");
    // Preserve project Markdown assets. Registered package plugins are carried
    // through the project config above.
    for name in [
        "agent",
        "agents",
        "command",
        "commands",
        "reference",
        "references",
        "mode",
        "modes",
    ] {
        let src = project.join(name);
        if src.is_dir() {
            stage_assets(&src, &isolated.join(name))?;
        }
    }
    for name in ["plugin", "plugins"] {
        let src = project.join(name);
        if src.is_dir() {
            stage_assets(&src, &isolated.join(name))?;
        }
    }
    Ok(())
}

fn stage_assets(src: &Path, dest: &Path) -> Result<()> {
    if dest.is_symlink() {
        let inherited = fs::canonicalize(dest)?;
        fs::remove_file(dest)?;
        stage_assets(&inherited, dest)?;
    }
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = dest.join(entry.file_name());
        if entry.path().is_dir() {
            stage_assets(&entry.path(), &path)?;
        } else {
            if path.is_symlink() {
                fs::remove_file(&path)?;
            }
            symlink(entry.path(), path)?;
        }
    }
    Ok(())
}

fn stage_selected_hooks(plan: &Plan, isolated: &Path) -> Result<()> {
    let destination = isolated.join("plugins");
    fs::create_dir(&destination)?;
    for (path, name) in selected_hooks(plan)? {
        symlink(path, destination.join(name))?;
    }
    Ok(())
}

fn selected_hooks(plan: &Plan) -> Result<Vec<(PathBuf, std::ffi::OsString)>> {
    let mut selected = Vec::new();
    for (ordinal, profile) in plan.hooks.iter().enumerate() {
        let dir = profile.path.join("plugins");
        let mut plugins = fs::read_dir(&dir)
            .with_context(|| format!("reading OpenCode hooks at {}", dir.display()))?
            .collect::<std::io::Result<Vec<_>>>()?;
        plugins.sort_by_key(|entry| entry.file_name());
        let mut count = 0;
        for entry in plugins {
            let path = entry.path();
            let supported_file = path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| matches!(ext, "js" | "ts"));
            if !supported_file && !path.is_dir() {
                continue;
            }
            let path = fs::canonicalize(&path)
                .with_context(|| format!("resolving OpenCode plugin {}", path.display()))?;
            let mut name = std::ffi::OsString::from(format!("kitrun-{ordinal:06}-"));
            name.push(entry.file_name());
            selected.push((path, name));
            count += 1;
        }
        if count == 0 {
            bail!(
                "OpenCode hook profile {} has no plugin entry in {}",
                profile.name,
                dir.display()
            );
        }
    }
    Ok(selected)
}

fn file_url(path: &Path) -> Result<String> {
    let path = fs::canonicalize(path)
        .with_context(|| format!("resolving OpenCode plugin {}", path.display()))?;
    let text = path
        .to_str()
        .context("OpenCode plugin path must be UTF-8")?;
    let mut result = String::from("file://");
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            result.push(char::from(byte));
        } else {
            use std::fmt::Write;
            write!(result, "%{byte:02X}")?;
        }
    }
    Ok(result)
}

fn merge(base: &mut Value, next: Value) {
    match (base, next) {
        (Value::Object(base), Value::Object(next)) => {
            for (key, value) in next {
                merge(base.entry(key).or_insert(Value::Null), value);
            }
        }
        (Value::Array(base), Value::Array(next)) => base.extend(next),
        (base, next) => *base = next,
    }
}

fn stage_session_model(isolated: &Path, plan: &Plan, resume_id: Option<&str>) -> Result<()> {
    let provider = provider_id(plan)?;
    let model = plan
        .model_id
        .as_deref()
        .context("OpenCode target requires a model mapping")?;
    let plugin = isolated.join("plugins");
    fs::create_dir_all(&plugin)?;
    if plugin.is_symlink() {
        let native = fs::canonicalize(&plugin)?;
        fs::remove_file(&plugin)?;
        stage_assets(&native, &plugin)?;
    }
    // OpenCode uses the starting agent's native model ahead of the global default.
    // Set the target on primary agents, and switch the existing session on resume.
    let model = json!({"providerID": provider, "id": model});
    let switch_model = resume_id
        .map(|id| {
            format!(
                "await ctx.session.switchModel({});",
                json!({"sessionID": id, "model": model})
            )
        })
        .unwrap_or_default();
    write_private(
        &plugin.join("kitrun-session-model.js"),
        &format!(
            "export default {{
                id: 'kitrun-session-model',
                async setup(ctx) {{
                    const model = {model};
                    const transform = await ctx.agent.transform(editor => {{
                        for (const agent of editor.list()) {{
                            if (agent.mode !== 'subagent') {{
                                editor.update(agent.id, draft => {{ draft.model = model; }});
                            }}
                        }}
                    }});
                    {switch_model}
                    return () => transform.dispose();
                }}
            }};"
        ),
    )
}

fn provider_id(plan: &Plan) -> Result<&str> {
    let provider = plan
        .provider
        .as_deref()
        .context("OpenCode target requires a provider")?;
    Ok(if provider == "amazon-bedrock-runtime" {
        "amazon-bedrock"
    } else {
        provider
    })
}

fn target(command: &mut Command, plan: &Plan, overlay: &mut Value) -> Result<()> {
    let provider = provider_id(plan)?;
    let model = plan
        .model_id
        .as_deref()
        .context("OpenCode target requires a model mapping")?;
    overlay["model"] = json!({"providerID": provider, "model": model});
    if let Some(region) = &plan.region {
        overlay["providers"][provider]["settings"]["region"] = json!(region);
        if provider == "amazon-bedrock" {
            command.env("AWS_REGION", region);
            command.env("AWS_DEFAULT_REGION", region);
        }
    }
    if !plan.credentials.is_empty() {
        let vars = plan.credentials.keys().collect::<Vec<_>>();
        overlay["providers"][provider]["env"] = json!(vars);
    }
    Ok(())
}
