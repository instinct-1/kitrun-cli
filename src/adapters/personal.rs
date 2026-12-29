use crate::model::{Plan, Source};
use anyhow::{Context, Result};
use serde_json::{Map, Value};
use std::{
    fs,
    io::Write,
    os::unix::fs::{OpenOptionsExt, symlink},
    path::Path,
};

pub(crate) fn hooks(plan: &Plan) -> Result<Map<String, Value>> {
    let mut combined: Map<String, Value> = Map::new();
    for profile in &plan.hooks {
        let path = profile.path.join("hooks.json");
        for (event, groups) in read_hook_file(&path)? {
            let registrations = combined
                .entry(event)
                .or_insert_with(|| Value::Array(Vec::new()));
            registrations
                .as_array_mut()
                .unwrap()
                .extend(groups.as_array().unwrap().iter().cloned());
        }
    }
    Ok(combined)
}

pub(crate) fn read_hook_file(path: &Path) -> Result<Map<String, Value>> {
    let hook_file: Value = crate::config::read_json(path)?;
    let events = hook_file
        .get("hooks")
        .and_then(Value::as_object)
        .with_context(|| format!("{} must contain a hooks object", path.display()))?;
    for (event, groups) in events {
        let location = || format!("{event} in {}", path.display());
        let groups = groups
            .as_array()
            .with_context(|| format!("{} must contain an array", location()))?;
        for group in groups {
            if group
                .get("matcher")
                .is_some_and(|matcher| !matcher.is_string())
            {
                anyhow::bail!("{} has a hook group with a non-string matcher", location());
            }
            let actions = group
                .get("hooks")
                .and_then(Value::as_array)
                .with_context(|| {
                    format!("{} has a hook group without a hooks array", location())
                })?;
            for action in actions {
                let kind = action
                    .get("type")
                    .and_then(Value::as_str)
                    .filter(|kind| !kind.is_empty())
                    .with_context(|| format!("{} has a hook without a type", location()))?;
                let field = match kind {
                    "command" => "command",
                    "http" => "url",
                    "prompt" | "agent" => "prompt",
                    _ => continue,
                };
                if action
                    .get(field)
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
                {
                    anyhow::bail!("{} has a {kind} hook without {field}", location());
                }
            }
        }
    }
    Ok(events.clone())
}

pub(crate) fn copy_skill(source: &Source, root: &Path) -> Result<()> {
    fs::create_dir_all(root)?;
    let path = root.join(&source.name);
    fs::create_dir(&path)?;
    // Keep the containing directory real for native discovery. Preserve resource
    // references, including native skill paths that are themselves symlinks.
    for entry in fs::read_dir(&source.path)? {
        let entry = entry?;
        let dest = path.join(entry.file_name());
        if entry.file_name() == "SKILL.md" {
            fs::copy(entry.path(), dest)?;
        } else {
            symlink(entry.path(), dest)?;
        }
    }
    Ok(())
}

pub(super) fn private_file(path: &Path, content: &[u8]) -> Result<()> {
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .and_then(|mut file| file.write_all(content))
        .with_context(|| format!("writing {}", path.display()))
}
