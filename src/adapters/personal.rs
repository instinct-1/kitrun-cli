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
        let hook_file: Value = crate::config::read_json(&path)?;
        let events = hook_file
            .get("hooks")
            .and_then(Value::as_object)
            .with_context(|| format!("{} must contain a hooks object", path.display()))?;
        for (event, groups) in events {
            let groups = groups
                .as_array()
                .with_context(|| format!("{event} in {} must contain an array", path.display()))?;
            let registrations = combined
                .entry(event)
                .or_insert_with(|| Value::Array(Vec::new()));
            registrations
                .as_array_mut()
                .unwrap()
                .extend(groups.iter().cloned());
        }
    }
    Ok(combined)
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
