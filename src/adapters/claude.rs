use super::{copy_skill, hooks, instructions};
use crate::{config, model::Plan};
use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, symlink},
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
    let LaunchSettings {
        native,
        user_settings,
        overlay,
        excluded,
    } = launch_settings(command, plan)?;
    let stage = run_dir.join("claude-content");
    if let Some(settings) = &user_settings {
        let home = run_dir.join("claude-home");
        stage_user_home(command, plan, &native, &home, settings)?;
    }
    let plugin = run_dir.join("claude-plugin");
    for skill in &plan.skills {
        if excluded.contains(&skill.name)
            || (!excluded.is_empty() && excluded.contains(&config::skill_identity(skill)?))
        {
            // A distinct namespace allows the personal copy while the plain
            // repository skill name is disabled.
            copy_skill(skill, &plugin.join("skills"))?;
        } else if skill.origin == "repository" {
            if skill
                .path
                .parent()
                .is_some_and(|p| p.ends_with(".agents/skills"))
            {
                copy_skill(skill, &stage.join(".claude/skills"))?;
            }
        } else if plan.selection.skills.is_some() {
            copy_skill(skill, &run_dir.join("claude-home/skills"))?;
        } else if user_settings.is_some() && !skill.path.starts_with(native.join("skills")) {
            copy_skill(skill, &stage.join(".claude/skills"))?;
        }
    }
    if plugin.is_dir() {
        fs::create_dir(plugin.join(".claude-plugin"))?;
        fs::write(
            plugin.join(".claude-plugin/plugin.json"),
            r#"{"name":"kitrun","version":"1.0.0"}"#,
        )?;
        command.arg("--plugin-dir").arg(&plugin);
    }
    if stage.is_dir() {
        command.env("CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD", "1");
        command.arg("--add-dir").arg(&stage);
    }
    if !overlay.is_empty() {
        let path = run_dir.join("claude-settings.json");
        super::private_file(&path, &serde_json::to_vec(&overlay)?)?;
        command.arg("--settings").arg(path);
    }

    let text = instructions(plan)?;
    if !text.is_empty() {
        command.args(["--append-system-prompt", &text]);
    }
    if !text.is_empty() || resume_id.is_some() {
        command.args(["--system-prompt-snapshot", "off"]);
    }
    if let Some(id) = resume_id {
        command.args(["--resume", id]);
    } else if let Some(id) = new_id {
        command.args(["--session-id", id]);
    }
    Ok(())
}

fn stage_user_home(
    command: &mut Command,
    plan: &Plan,
    native: &Path,
    staged: &Path,
    settings: &Map<String, Value>,
) -> Result<()> {
    fs::create_dir(staged)?;
    super::private_file(
        &staged.join("settings.json"),
        &serde_json::to_vec(settings)?,
    )?;

    // Claude relocates global configuration, credentials and session state along
    // with settings. Keep them backed by the ordinary native paths.
    let global_config = if config::env_path("CLAUDE_CONFIG_DIR").is_some() {
        native.join(".claude.json")
    } else {
        std::path::absolute(config::home()?)?.join(".claude.json")
    };
    let secure_storage = config::env_path("CLAUDE_SECURESTORAGE_CONFIG_DIR")
        .map(std::path::absolute)
        .transpose()?
        .unwrap_or_else(|| native.to_owned());
    for name in ["projects", "tasks", "file-history", "sessions", "backups"] {
        let path = native.join(name);
        fs::DirBuilder::new()
            .mode(0o700)
            .recursive(true)
            .create(&path)?;
        symlink(path, staged.join(name))?;
    }
    symlink(global_config, staged.join(".claude.json"))?;
    symlink(native.join("history.jsonl"), staged.join("history.jsonl"))?;
    for entry in fs::read_dir(native)? {
        let entry = entry?;
        let name = entry.file_name();
        if matches!(
            name.to_str(),
            Some(
                ".claude.json"
                    | "settings.json"
                    | "history.jsonl"
                    | "projects"
                    | "tasks"
                    | "file-history"
                    | "sessions"
                    | "backups"
            )
        ) || (plan.selection.skills.is_some()
            && matches!(name.to_str(), Some("skills" | "commands")))
        {
            continue;
        }
        symlink(entry.path(), staged.join(name))?;
    }
    command.env("CLAUDE_CONFIG_DIR", staged);
    command.env("CLAUDE_SECURESTORAGE_CONFIG_DIR", secure_storage);
    Ok(())
}

pub(super) fn validate(plan: &Plan) -> Result<()> {
    launch_settings(&mut Command::new("claude"), plan)?;
    Ok(())
}

struct LaunchSettings {
    native: PathBuf,
    user_settings: Option<Map<String, Value>>,
    overlay: Map<String, Value>,
    excluded: Vec<String>,
}

fn launch_settings(command: &mut Command, plan: &Plan) -> Result<LaunchSettings> {
    if let Some(provider) = &plan.provider {
        let flag = match provider.as_str() {
            "amazon-bedrock-runtime" => Some("CLAUDE_CODE_USE_BEDROCK"),
            "google-vertex-ai" => Some("CLAUDE_CODE_USE_VERTEX"),
            "microsoft-foundry" => Some("CLAUDE_CODE_USE_FOUNDRY"),
            "anthropic" => None,
            _ => bail!("claude target provider {provider} is not supported"),
        };
        for key in [
            "CLAUDE_CODE_USE_BEDROCK",
            "CLAUDE_CODE_USE_VERTEX",
            "CLAUDE_CODE_USE_FOUNDRY",
            "CLAUDE_CODE_USE_MANTLE",
            "CLAUDE_CODE_USE_ANTHROPIC_AWS",
            "CLAUDE_CODE_USE_ANTHROPIC_GOOGLE_CLOUD",
            "CLAUDE_CODE_USE_GATEWAY",
        ] {
            command.env(key, if flag == Some(key) { "1" } else { "0" });
        }
        if let Some(region) = &plan.region {
            match provider.as_str() {
                "amazon-bedrock-runtime" => {
                    command.env("AWS_REGION", region);
                }
                "google-vertex-ai" => {
                    command.env("CLOUD_ML_REGION", region);
                }
                _ => bail!("claude target provider {provider} does not accept a region"),
            }
        }
    } else if plan.region.is_some() {
        bail!("claude target region requires a provider");
    }
    if let Some(model) = &plan.model_id {
        command.args(["--model", model]);
    }

    let native = std::path::absolute(config::claude_home()?)?;
    let alternate = plan
        .base_config
        .as_ref()
        .is_some_and(|path| *path != native.join("settings.json"));
    let isolate_user = plan.selection.skills.is_some() || plan.manage_hooks || alternate;
    let mut settings = plan
        .base_config
        .as_deref()
        .map(config::read_json)
        .transpose()?
        .unwrap_or_default();
    if plan.manage_hooks {
        if !plan.hooks.is_empty() {
            check_hook_settings(&plan.cwd, plan.base_config.as_deref(), &settings)?;
        }
        settings.insert("hooks".into(), Value::Object(hooks(plan)?));
    }

    let mut overlay = Map::new();
    if plan.provider.is_some() {
        // Claude's settings env block can override inherited process variables.
        // Put routing flags in the launch overlay as well, with managed priority
        // still controlled by Claude.
        let env = overlay.entry("env").or_insert_with(|| json!({}));
        let env = env
            .as_object_mut()
            .context("claude settings env must be an object")?;
        for (key, value) in command.get_envs() {
            let key = key.to_string_lossy();
            if (key.starts_with("CLAUDE_CODE_USE_")
                || key == "AWS_REGION"
                || key == "CLOUD_ML_REGION")
                && let Some(value) = value
            {
                env.insert(key.into_owned(), json!(value.to_string_lossy()));
            }
        }
    }

    let mut excluded = if plan.selection.ignore_repo_skills {
        repository_skill_names(&plan.cwd)?
    } else {
        Vec::new()
    };
    if plan.manage_skills {
        for skill in plan.shadowed_skills.iter().filter(|skill| {
            skill.origin == "repository"
                && skill
                    .path
                    .parent()
                    .is_some_and(|p| p.ends_with(".claude/skills"))
        }) {
            excluded.push(skill.name.clone());
            excluded.push(config::skill_identity(skill)?);
        }
    }
    excluded.sort();
    excluded.dedup();
    if !excluded.is_empty() {
        let overrides = overlay.entry("skillOverrides").or_insert_with(|| json!({}));
        let overrides = overrides
            .as_object_mut()
            .context("claude skillOverrides must be an object")?;
        for name in &excluded {
            overrides.insert(name.clone(), json!("off"));
        }
    }
    Ok(LaunchSettings {
        native,
        user_settings: isolate_user.then_some(settings),
        overlay,
        excluded,
    })
}

fn hook_setting(settings: &Map<String, Value>, path: &Path, key: &str) -> Result<Option<bool>> {
    match settings.get(key) {
        None => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        Some(_) => bail!("Claude {key} in {} must be a boolean", path.display()),
    }
}

fn check_hook_settings(
    cwd: &Path,
    base: Option<&Path>,
    settings: &Map<String, Value>,
) -> Result<()> {
    #[cfg(target_os = "macos")]
    let managed = Path::new("/Library/Application Support/ClaudeCode");
    #[cfg(not(target_os = "macos"))]
    let managed = Path::new("/etc/claude-code");
    check_hook_settings_with_policy(cwd, base, settings, managed)
}

fn check_hook_settings_with_policy(
    cwd: &Path,
    base: Option<&Path>,
    settings: &Map<String, Value>,
    managed: &Path,
) -> Result<()> {
    let mut disabled = None;
    if let Some(path) = base {
        set_hook_disable(&mut disabled, settings, path)?;
    }

    let root = crate::history::worktree(cwd)?;
    let cwd = fs::canonicalize(cwd)?;
    // Claude still reads a legacy local file from the starting directory.
    // When both local files exist, the worktree-root setting wins.
    let mut project = vec![
        cwd.join(".claude/settings.json"),
        cwd.join(".claude/settings.local.json"),
    ];
    if root != cwd {
        project.push(root.join(".claude/settings.local.json"));
    }
    for path in project.into_iter().filter(|path| path.is_file()) {
        set_hook_disable(&mut disabled, &config::read_json(&path)?, &path)?;
    }

    let mut paths = vec![managed.join("managed-settings.json")];
    let fragments = managed.join("managed-settings.d");
    if fragments.is_dir() {
        let mut drop_ins = Vec::new();
        for entry in fs::read_dir(fragments)? {
            let path = entry?.path();
            if path.extension().is_some_and(|ext| ext == "json")
                && !path
                    .file_name()
                    .is_some_and(|n| n.as_encoded_bytes().starts_with(b"."))
            {
                drop_ins.push(path);
            }
        }
        drop_ins.sort();
        paths.extend(drop_ins);
    }
    let mut managed_only = None;
    for path in paths.into_iter().filter(|path| path.is_file()) {
        let policy = config::read_json(&path)?;
        set_hook_disable(&mut disabled, &policy, &path)?;
        if let Some(value) = hook_setting(&policy, &path, "allowManagedHooksOnly")? {
            managed_only = value.then_some(path);
        }
    }
    if let Some(path) = disabled {
        bail!(
            "Claude disableAllHooks in {} conflicts with the selected hook profiles",
            path.display()
        );
    }
    if let Some(path) = managed_only {
        bail!(
            "Claude allowManagedHooksOnly in {} conflicts with the selected hook profiles",
            path.display()
        );
    }
    Ok(())
}

fn set_hook_disable(
    disabled: &mut Option<PathBuf>,
    settings: &Map<String, Value>,
    path: &Path,
) -> Result<()> {
    if let Some(value) = hook_setting(settings, path, "disableAllHooks")? {
        *disabled = value.then(|| path.to_path_buf());
    }
    Ok(())
}

fn repository_skill_names(cwd: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    let root = cwd
        .ancestors()
        .find(|path| path.join(".git").exists())
        .unwrap_or(cwd);
    for ancestor in cwd.ancestors().take_while(|p| p.starts_with(root)) {
        let dir = ancestor.join(".claude/skills");
        if dir.is_dir() {
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.join("SKILL.md").is_file() {
                    names.push(entry.file_name().to_string_lossy().into_owned());
                    names.extend(crate::admin::native_name(&path)?);
                }
            }
        }
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_hook_policy_takes_priority_over_user_and_project_settings() {
        let path = std::env::temp_dir().join(format!("kitrun-claude-{}", uuid::Uuid::new_v4()));
        let project = path.join("repo");
        let managed = path.join("policy");
        let drop_ins = managed.join("managed-settings.d");
        fs::create_dir_all(project.join(".claude")).unwrap();
        fs::create_dir_all(&drop_ins).unwrap();
        let base = path.join("settings.json");
        let local = project.join(".claude/settings.local.json");
        fs::write(&local, r#"{"disableAllHooks":true}"#).unwrap();
        let policy = managed.join("managed-settings.json");
        fs::write(&policy, r#"{"disableAllHooks":true}"#).unwrap();
        let user = Map::new();
        let check = || check_hook_settings_with_policy(&project, Some(&base), &user, &managed);
        let error = check().unwrap_err().to_string();
        assert!(error.contains(policy.to_str().unwrap()), "{error}");

        fs::write(
            drop_ins.join("10-enablement.json"),
            r#"{"disableAllHooks":false}"#,
        )
        .unwrap();
        check().unwrap();

        let lock = drop_ins.join("20-managed-only.json");
        fs::write(&lock, r#"{"allowManagedHooksOnly":true}"#).unwrap();
        let error = check().unwrap_err().to_string();
        assert!(error.contains("allowManagedHooksOnly"), "{error}");
        assert!(error.contains(lock.to_str().unwrap()), "{error}");
        fs::remove_dir_all(path).unwrap();
    }
}
