use super::{instructions, link_skills, toml_table, write_private};
use crate::{config::kimi_home, model::Plan};
use anyhow::{Context, Result, bail};
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, symlink},
    path::{Path, PathBuf},
    process::Command,
};
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, TableLike, value};

pub(super) fn prepare(
    command: &mut Command,
    plan: &Plan,
    run_dir: &Path,
    resume_id: Option<&str>,
) -> Result<()> {
    let native = std::path::absolute(kimi_home()?)?;
    let manage_skills = plan.manage_skills || plan.selection.ignore_repo_skills;
    let (config, resume_context) =
        launch_config(command, plan, &native, run_dir, resume_id, manage_skills)?;
    if manage_skills {
        let dir = run_dir.join("kimi-skills");
        link_skills(&dir, &plan.skills)?;
        command.arg("--skills-dir").arg(dir);
    }

    let home = run_dir.join("kimi-home");
    fs::create_dir(&home)?;
    if let Some((path, content)) = resume_context {
        write_private(&path, &content)?;
    }
    write_private(&home.join("config.toml"), &config.to_string())?;

    if !plan.instructions.is_empty() {
        let mut text = read_optional(&native.join("AGENTS.md"))?;
        text.push_str("\n\n");
        text.push_str(&instructions(plan)?);
        write_private(&home.join("AGENTS.md"), &text)?;
    } else if native.join("AGENTS.md").is_file() {
        write_private(
            &home.join("AGENTS.md"),
            &read_optional(&native.join("AGENTS.md"))?,
        )?;
    }

    // Share native history and the per-project trust decisions Kimi records.
    for name in ["sessions", "database", "locks", "workspace-trust"] {
        let path = native.join(name);
        fs::DirBuilder::new()
            .mode(0o700)
            .recursive(true)
            .create(&path)
            .with_context(|| format!("creating Kimi state directory {}", path.display()))?;
        symlink(path, home.join(name))?;
    }
    for name in [
        "credentials",
        "agents",
        "skills",
        "plugins",
        "mcp.json",
        "tui.toml",
        "device_id",
        "region.json",
        "projects.json",
        "workspaces.json",
    ] {
        if name == "plugins" && (plan.manage_hooks || manage_skills) {
            // Personal plugins can supply hooks and skills outside config.toml.
            isolate_plugins(
                &native.join(name),
                Some(&home.join(name)),
                plan.manage_hooks,
                manage_skills,
            )?;
            continue;
        }
        let path = native.join(name);
        if path.exists() {
            if path.is_dir() {
                symlink(path, home.join(name))?;
            } else {
                write_private(&home.join(name), &fs::read_to_string(path)?)?;
            }
        }
    }
    command.env("KIMI_CODE_HOME", home);
    if let Some(id) = resume_id {
        command.args(["--session", id]);
    }
    Ok(())
}

pub(super) fn validate(plan: &Plan, resume_id: Option<&str>) -> Result<()> {
    let native = std::path::absolute(kimi_home()?)?;
    let manage_skills = plan.manage_skills || plan.selection.ignore_repo_skills;
    launch_config(
        &mut Command::new("kimi"),
        plan,
        &native,
        Path::new("."),
        resume_id,
        manage_skills,
    )?;
    if plan.manage_hooks || manage_skills {
        isolate_plugins(
            &native.join("plugins"),
            None,
            plan.manage_hooks,
            manage_skills,
        )?;
    }
    Ok(())
}

fn launch_config(
    command: &mut Command,
    plan: &Plan,
    native: &Path,
    run_dir: &Path,
    resume_id: Option<&str>,
    manage_skills: bool,
) -> Result<(DocumentMut, Option<(PathBuf, String)>)> {
    let native_config = native.join("config.toml");
    let base = plan.base_config.as_deref().unwrap_or(&native_config);
    let mut config = read_config(base, base == native_config)?;
    if plan.manage_hooks {
        config["hooks"] = Item::ArrayOfTables(selected_hooks(plan)?);
    }
    if manage_skills {
        config.remove("extra_skill_dirs");
        config.remove("extraSkillDirs");
    }
    let resume_context = if resume_id.is_none() {
        register_session_hook(&mut config, run_dir)?;
        None
    } else if !plan.instructions.is_empty() || manage_skills {
        Some(register_resume_context(
            &mut config,
            plan,
            run_dir,
            manage_skills,
        )?)
    } else {
        None
    };
    if plan.target.is_some() {
        target(command, plan, &mut config)?;
    }
    Ok((config, resume_context))
}

fn read_optional(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error).with_context(|| format!("reading {}", path.display())),
    }
}

fn read_config(path: &Path, optional: bool) -> Result<DocumentMut> {
    let text = if optional {
        read_optional(path)?
    } else {
        fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?
    };
    text.parse()
        .with_context(|| format!("parsing {}", path.display()))
}

fn selected_hooks(plan: &Plan) -> Result<ArrayOfTables> {
    let mut hooks = ArrayOfTables::new();
    for profile in &plan.hooks {
        let path = profile.path.join("hooks.toml");
        let config = read_config(&path, false)?;
        let registrations = config
            .get("hooks")
            .and_then(Item::as_array_of_tables)
            .with_context(|| format!("{} must define [[hooks]]", path.display()))?;
        for registration in registrations {
            for key in ["event", "command"] {
                if registration
                    .get(key)
                    .and_then(Item::as_str)
                    .is_none_or(str::is_empty)
                {
                    bail!("{} has a hook with no {key}", path.display());
                }
            }
            hooks.push(registration.clone());
        }
    }
    Ok(hooks)
}

fn register_session_hook(config: &mut DocumentMut, run_dir: &Path) -> Result<()> {
    let marker = run_dir.join("kimi-session.json");
    let temp = run_dir.join("kimi-session.tmp");
    let marker = shell_quote(&marker)?;
    let temp = shell_quote(&temp)?;
    let mut registration = Table::new();
    registration["event"] = value("SessionStart");
    registration["matcher"] = value("startup");
    registration["command"] = value(format!(
        "if [ ! -e {marker} ]; then cat > {temp} && mv {temp} {marker}; fi"
    ));
    append_hook(config, registration)
}

fn register_resume_context(
    config: &mut DocumentMut,
    plan: &Plan,
    run_dir: &Path,
    manage_skills: bool,
) -> Result<(PathBuf, String)> {
    let mut context = instructions(plan)?;
    if manage_skills {
        context.push_str("\n\nCurrent user and repository skills for this session");
        for skill in &plan.skills {
            context.push_str("\n- ");
            context.push_str(&skill.name);
        }
        if plan.skills.is_empty() {
            context.push_str("\n- None");
        }
    }
    let path = run_dir.join("kimi-resume-context.json");
    let content = serde_json::to_string(
        &serde_json::json!({"hookSpecificOutput": {"additionalContext": context}}),
    )?;
    let mut registration = Table::new();
    registration["event"] = value("UserPromptSubmit");
    registration["command"] = value(format!("cat {}", shell_quote(&path)?));
    append_hook(config, registration)?;
    Ok((path, content))
}

fn append_hook(config: &mut DocumentMut, registration: Table) -> Result<()> {
    let mut hooks = match config.remove("hooks") {
        Some(Item::ArrayOfTables(hooks)) => hooks,
        Some(Item::Value(toml_edit::Value::Array(hooks))) => {
            let mut registrations = ArrayOfTables::new();
            for hook in &hooks {
                let table = hook
                    .as_inline_table()
                    .context("Kimi hooks must contain TOML tables")?;
                registrations.push(table.clone().into_table());
            }
            registrations
        }
        Some(_) => bail!("Kimi hooks must be a TOML array"),
        None => ArrayOfTables::new(),
    };
    hooks.push(registration);
    config["hooks"] = Item::ArrayOfTables(hooks);
    Ok(())
}

fn shell_quote(path: &Path) -> Result<String> {
    let text = path.to_str().context("Kimi run directory must be UTF-8")?;
    Ok(format!("'{}'", text.replace('\'', "'\\''")))
}

fn get_table<'a>(config: &'a DocumentMut, name: &str) -> Option<&'a dyn TableLike> {
    config.get(name).and_then(Item::as_table_like)
}

fn target(command: &mut Command, plan: &Plan, config: &mut DocumentMut) -> Result<()> {
    let provider = plan
        .provider
        .as_deref()
        .context("Kimi target requires a provider")?;
    let model = plan
        .model_id
        .as_deref()
        .context("Kimi target requires a model mapping")?;
    let bedrock = provider == "amazon-bedrock-runtime";
    let providers = get_table(config, "providers");
    let models = get_table(config, "models");
    let alias = models.and_then(|models| {
        models.iter().find_map(|(_, item)| {
            let alias = item.as_table_like()?;
            let key = alias.get("provider")?.as_str()?;
            let entry = providers?.get(key)?.as_table_like()?;
            let is_bedrock = entry
                .get("base_url")
                .and_then(Item::as_str)
                .is_some_and(|url| {
                    url.starts_with("https://bedrock-runtime.")
                        && url.ends_with(".amazonaws.com/openai/v1")
                });
            (alias.get("model").and_then(Item::as_str) == Some(model)
                && (key == provider || (bedrock && is_bedrock)))
                .then_some((item.clone(), key.to_owned()))
        })
    });
    let (mut alias, native_provider) =
        alias.unwrap_or_else(|| (Item::Table(Table::new()), provider.to_owned()));
    let mut entry = providers
        .and_then(|providers| providers.get(&native_provider))
        .cloned()
        .unwrap_or_else(|| Item::Table(Table::new()));
    let provider_table = entry
        .as_table_like_mut()
        .context("Kimi provider must be a TOML table")?;
    if bedrock {
        let region = plan
            .region
            .as_deref()
            .context("Kimi Bedrock target requires a region")?;
        if region.is_empty()
            || !region
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        {
            bail!("invalid AWS region {region}");
        }
        let domain = if region.starts_with("cn-") {
            "amazonaws.com.cn"
        } else {
            "amazonaws.com"
        };
        provider_table.insert("type", value("openai"));
        provider_table.insert(
            "base_url",
            value(format!(
                "https://bedrock-runtime.{region}.{domain}/openai/v1"
            )),
        );
    } else if !provider_table.contains_key("type") {
        bail!("Kimi target provider {provider} is missing from the native configuration");
    }
    if let Some(region) = &plan.region {
        provider_table.insert("region", value(region));
    }
    let native_key = provider_table.get("api_key_env").and_then(Item::as_str);
    let binding = match plan.credentials.len() {
        0 => None,
        1 => plan.credentials.keys().next().map(String::as_str),
        _ => native_key.filter(|key| plan.credentials.contains_key(*key)),
    };
    if binding.is_none() && !plan.credentials.is_empty() {
        bail!(
            "Kimi target provider {provider} needs api_key_env to select among the configured credential bindings"
        );
    }
    if let Some(key) = binding.map(str::to_owned) {
        provider_table.remove("api_key");
        provider_table.remove("oauth");
        provider_table.remove("credential");
        provider_table.insert("api_key_env", value(key));
    }
    let alias_table = alias
        .as_table_like_mut()
        .context("Kimi model must be a TOML table")?;
    alias_table.insert("model", value(model));
    alias_table.insert("provider", value("kitrun-launch"));
    if !alias_table.contains_key("max_context_size") {
        alias_table.insert("max_context_size", value(262144));
    }

    toml_table(&mut config["providers"], "providers")?.insert("kitrun-launch", entry);
    toml_table(&mut config["models"], "models")?.insert("kitrun-launch", alias);
    config["default_model"] = value("kitrun-launch");
    command.env_remove("KIMI_MODEL_NAME");
    command.args(["--model", "kitrun-launch"]);
    Ok(())
}

fn isolate_plugins(
    native: &Path,
    isolated: Option<&Path>,
    hooks: bool,
    skills: bool,
) -> Result<()> {
    let path = native.join("installed.json");
    if !path.is_file() {
        return Ok(());
    }
    let mut data: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)
        .with_context(|| format!("reading {}", path.display()))?;
    let records = data["plugins"]
        .as_array_mut()
        .context("invalid Kimi installed plugin list")?;
    if let Some(isolated) = isolated {
        fs::create_dir(isolated)?;
    }
    for (index, record) in records.iter_mut().enumerate() {
        if record["enabled"].as_bool() != Some(true) {
            continue;
        }
        let root = Path::new(record["root"].as_str().context("Kimi plugin has no root")?);
        let manifest = ["kimi.plugin.json", ".kimi-plugin/plugin.json"]
            .into_iter()
            .find(|file| root.join(file).is_file())
            .with_context(|| format!("missing Kimi plugin manifest in {}", root.display()))?;
        let path = root.join(manifest);
        let mut data: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)
            .with_context(|| format!("parsing {}", path.display()))?;
        let object = data
            .as_object_mut()
            .context("invalid Kimi plugin manifest")?;
        let remove_hooks =
            hooks && (object.contains_key("hooks") || object.contains_key("sessionStart"));
        let remove_skills =
            skills && (object.contains_key("skills") || root.join("SKILL.md").is_file());
        if !remove_hooks && !remove_skills {
            continue;
        }
        if remove_hooks {
            object.remove("hooks");
            object.remove("sessionStart");
        }
        if remove_skills {
            object.insert("skills".into(), serde_json::json!([]));
            object.remove("skillInstructions");
        }
        let Some(isolated) = isolated else {
            continue;
        };
        let destination = isolated.join(index.to_string());
        copy_plugin(root, &destination, Some(Path::new(manifest)))?;
        write_private(&destination.join(manifest), &serde_json::to_string(&data)?)?;
        record["root"] = serde_json::json!(destination);
    }
    if let Some(isolated) = isolated {
        write_private(
            &isolated.join("installed.json"),
            &serde_json::to_string(&data)?,
        )?;
    }
    Ok(())
}

fn copy_plugin(source: &Path, destination: &Path, skip: Option<&Path>) -> Result<()> {
    fs::create_dir(destination)?;
    for item in fs::read_dir(source)? {
        let item = item?;
        let name = item.file_name();
        let nested_skip = skip.and_then(|path| path.strip_prefix(&name).ok());
        if nested_skip.is_some_and(|path| path.as_os_str().is_empty()) {
            continue;
        }
        let target = destination.join(&name);
        let kind = item.file_type()?;
        if kind.is_symlink() {
            symlink(fs::read_link(item.path())?, target)?;
        } else if kind.is_dir() {
            copy_plugin(&item.path(), &target, nested_skip)?;
        } else if kind.is_file() {
            fs::copy(item.path(), target)?;
        }
    }
    Ok(())
}
