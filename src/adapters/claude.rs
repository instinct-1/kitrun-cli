use super::{copy_skill, hooks, instructions};
use crate::model::Plan;
use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use std::{
    fs,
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
    let LaunchSettings {
        native,
        isolate_user,
        settings,
        excluded,
    } = launch_settings(command, plan)?;
    let stage = run_dir.join("claude-content");
    if isolate_user {
        // Keep the real Claude home for keychain sign-in, session history, and
        // policy. Reapply the user's settings, with only selected hooks removed.
        command.args(["--setting-sources", "project,local"]);
        let staged = stage.join(".claude");
        for entry in ["CLAUDE.md", "rules", "agents", "commands"] {
            if (entry != "commands" || plan.selection.skills.is_none())
                && native.join(entry).exists()
            {
                fs::create_dir_all(&staged)?;
                symlink(native.join(entry), staged.join(entry))?;
            }
        }
    }
    let plugin = run_dir.join("claude-plugin");
    for skill in &plan.skills {
        if excluded.contains(&skill.name) {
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
        } else if isolate_user {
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
    if !settings.is_empty() {
        let path = run_dir.join("claude-settings.json");
        super::private_file(&path, &serde_json::to_vec(&settings)?)?;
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

pub(super) fn validate(plan: &Plan) -> Result<()> {
    launch_settings(&mut Command::new("claude"), plan)?;
    Ok(())
}

struct LaunchSettings {
    native: PathBuf,
    isolate_user: bool,
    settings: Map<String, Value>,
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

    let native = crate::config::claude_home()?;
    let alternate = plan
        .base_config
        .as_ref()
        .is_some_and(|path| *path != native.join("settings.json"));
    let isolate_user = plan.selection.skills.is_some() || plan.manage_hooks || alternate;
    let mut settings = Map::new();
    if let Some(path) = &plan.base_config {
        let base = crate::config::read_json(path)?;
        if isolate_user {
            settings = base;
        }
    }
    if plan.manage_hooks {
        // A content selection must never grant permission to run hooks.
        // Omit inherited false so the generated high-priority overlay cannot
        // re-enable hooks that a project or a managed policy disabled.
        let base_disabled = plan
            .base_config
            .as_deref()
            .map(|path| hooks_disabled(&settings, path))
            .transpose()?
            .unwrap_or(false);
        if !base_disabled {
            settings.remove("disableAllHooks");
        }
        if !plan.hooks.is_empty() {
            if base_disabled {
                bail!(
                    "Claude disableAllHooks in {} conflicts with the selected hook profiles",
                    plan.base_config.as_deref().unwrap().display()
                );
            }
            check_hook_settings(&plan.cwd)?;
        }
        settings.insert("hooks".into(), Value::Object(hooks(plan)?));
    }

    if plan.provider.is_some() {
        // Claude's settings env block can override inherited process variables.
        // Put routing flags in the launch overlay as well, with managed priority
        // still controlled by Claude.
        let overlay = settings.entry("env").or_insert_with(|| json!({}));
        let overlay = overlay
            .as_object_mut()
            .context("claude settings env must be an object")?;
        for (key, value) in command.get_envs() {
            let key = key.to_string_lossy();
            if (key.starts_with("CLAUDE_CODE_USE_")
                || key == "AWS_REGION"
                || key == "CLOUD_ML_REGION")
                && let Some(value) = value
            {
                overlay.insert(key.into_owned(), json!(value.to_string_lossy()));
            }
        }
    }

    let excluded = if plan.selection.ignore_repo_skills {
        repository_skill_names(&plan.cwd)?
    } else {
        Vec::new()
    };
    if !excluded.is_empty() {
        let overrides = settings
            .entry("skillOverrides")
            .or_insert_with(|| json!({}));
        let overrides = overrides
            .as_object_mut()
            .context("claude skillOverrides must be an object")?;
        for name in &excluded {
            overrides.insert(name.clone(), json!("off"));
        }
    }
    Ok(LaunchSettings {
        native,
        isolate_user,
        settings,
        excluded,
    })
}

fn hooks_disabled(settings: &Map<String, Value>, path: &Path) -> Result<bool> {
    match settings.get("disableAllHooks") {
        None => Ok(false),
        Some(Value::Bool(value)) => Ok(*value),
        Some(_) => bail!(
            "Claude disableAllHooks in {} must be a boolean",
            path.display()
        ),
    }
}

fn check_hook_settings(cwd: &Path) -> Result<()> {
    let root = crate::history::worktree(cwd)?;
    let mut paths = Vec::new();
    for directory in cwd.ancestors().take_while(|p| p.starts_with(&root)) {
        for name in ["settings.json", "settings.local.json"] {
            paths.push(directory.join(".claude").join(name));
        }
    }
    #[cfg(target_os = "macos")]
    let managed = Path::new("/Library/Application Support/ClaudeCode");
    #[cfg(not(target_os = "macos"))]
    let managed = Path::new("/etc/claude-code");
    paths.push(managed.join("managed-settings.json"));
    let fragments = managed.join("managed-settings.d");
    if fragments.is_dir() {
        for entry in fs::read_dir(fragments)? {
            let path = entry?.path();
            if path.extension().is_some_and(|ext| ext == "json")
                && !path
                    .file_name()
                    .is_some_and(|n| n.as_encoded_bytes().starts_with(b"."))
            {
                paths.push(path);
            }
        }
    }
    for path in paths.into_iter().filter(|p| p.is_file()) {
        let settings: Map<String, Value> = crate::config::read_json(&path)?;
        if hooks_disabled(&settings, &path)? {
            bail!(
                "Claude disableAllHooks in {} conflicts with the selected hook profiles",
                path.display()
            );
        }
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
                if entry.path().join("SKILL.md").is_file() {
                    names.push(entry.file_name().to_string_lossy().into_owned());
                }
            }
        }
    }
    Ok(names)
}
