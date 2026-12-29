use crate::adapters::toml_table;
use crate::model::Plan;
use anyhow::{Context, Result, bail};
use std::{
    collections::HashSet,
    env, fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
};
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, value};

fn link_existing(src: &Path, dst: &Path) -> Result<()> {
    if src.exists() {
        symlink(src, dst)
            .with_context(|| format!("Linking {} to {}", dst.display(), src.display()))?;
    }
    Ok(())
}

fn skill_files(dir: &Path, files: &mut Vec<PathBuf>, visited: &mut HashSet<PathBuf>) -> Result<()> {
    if !dir.is_dir() || !visited.insert(fs::canonicalize(dir)?) {
        return Ok(());
    }
    let file = dir.join("SKILL.md");
    if file.is_file() {
        files.push(file);
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_name().as_encoded_bytes().starts_with(b".") {
            skill_files(&entry.path(), files, visited)?;
        }
    }
    Ok(())
}

fn set_skills(
    doc: &mut DocumentMut,
    plan: &Plan,
    run: &Path,
    native: &Path,
    home: &Path,
) -> Result<()> {
    let dir = run.join("skills");
    if !plan.manage_skills {
        return link_existing(&native.join("skills"), &dir);
    }
    fs::create_dir_all(&dir)?;
    link_existing(&native.join("skills/.system"), &dir.join(".system"))?;
    let mut keep = HashSet::new();
    for skill in &plan.skills {
        if skill.origin == "repository" {
            keep.insert(fs::canonicalize(skill.path.join("SKILL.md"))?);
        } else {
            crate::adapters::copy_skill(skill, &dir)?;
        }
    }
    // Native discovery still scans ~/.agents and the repository under a private CODEX_HOME.
    let mut roots = vec![home.join(".agents/skills")];
    let worktree = crate::history::worktree(&plan.cwd)?;
    for ancestor in plan
        .cwd
        .ancestors()
        .take_while(|p| p.starts_with(&worktree))
    {
        roots.push(ancestor.join(".agents/skills"));
        roots.push(ancestor.join(".codex/skills"));
    }
    let mut files = Vec::new();
    let mut visited = HashSet::new();
    for root in roots {
        skill_files(&root, &mut files, &mut visited)?;
    }
    let mut entries = native_skill_config(doc)?;
    for file in files {
        if !keep.contains(&fs::canonicalize(&file)?) {
            let mut entry = Table::new();
            entry["path"] = value(file.to_string_lossy().as_ref());
            entry["enabled"] = value(false);
            entries.push(entry);
        }
    }
    if !entries.is_empty() {
        doc["skills"]["config"] = value(
            Item::ArrayOfTables(entries)
                .into_value()
                .expect("valid skill entries"),
        );
    }
    Ok(())
}

fn native_skill_config(doc: &mut DocumentMut) -> Result<ArrayOfTables> {
    let entries = match toml_table(&mut doc["skills"], "skills")?.remove("config") {
        Some(item) => item
            .into_array_of_tables()
            .map_err(|_| anyhow::anyhow!("Invalid native skills.config"))?,
        None => ArrayOfTables::new(),
    };
    Ok(entries)
}

fn hooks(plan: &Plan, native: &Path, run: &Path) -> Result<()> {
    let dest = run.join("hooks.json");
    if !plan.manage_hooks {
        return link_existing(&native.join("hooks.json"), &dest);
    }
    let events = crate::adapters::hooks(plan)?;
    fs::write(
        dest,
        serde_json::to_vec_pretty(&serde_json::json!({"hooks":events}))?,
    )?;
    Ok(())
}

pub fn inherited_files(plan: &Plan) -> Result<serde_json::Value> {
    let dir =
        crate::config::env_path("CODEX_HOME").unwrap_or(crate::config::home()?.join(".codex"));
    let root = crate::history::worktree(&plan.cwd)?;
    let mut directories = plan
        .cwd
        .ancestors()
        .take_while(|p| p.starts_with(&root))
        .collect::<Vec<_>>();
    directories.reverse();
    let instructions: Vec<_> = std::iter::once(dir.as_path())
        .chain(directories)
        .filter_map(|p| {
            ["AGENTS.override.md", "AGENTS.md"]
                .into_iter()
                .map(|file| p.join(file))
                .find(|file| file.is_file())
        })
        .collect();
    let hooks = dir.join("hooks.json");
    Ok(
        serde_json::json!({"instructions": instructions, "personalHooks": (!plan.manage_hooks && hooks.is_file()).then_some(hooks)}),
    )
}

// Codex keys a native hook approval by its absolute path and validates the
// saved hash against the hook definition. An inherited symlink has a new path.
fn inherit_hook_state(doc: &mut DocumentMut, native: &Path, run: &Path) {
    let Some(state) = doc
        .get_mut("hooks")
        .and_then(|item| item.get_mut("state"))
        .and_then(Item::as_table_like_mut)
    else {
        return;
    };
    let source = format!("{}:", native.join("hooks.json").display());
    let destination = run.join("hooks.json");
    let aliases: Vec<_> = state
        .iter()
        .filter_map(|(key, item)| {
            key.strip_prefix(&source)
                .map(|suffix| (format!("{}:{suffix}", destination.display()), item.clone()))
        })
        .collect();
    for (key, item) in aliases {
        state.insert(&key, item);
    }
}

pub(crate) fn validate(plan: &Plan) -> Result<()> {
    let mut config = launch_config(plan)?;
    if plan.manage_skills {
        native_skill_config(&mut config)?;
    }
    if plan.manage_hooks {
        crate::adapters::hooks(plan)?;
    } else {
        let native =
            crate::config::env_path("CODEX_HOME").unwrap_or(crate::config::home()?.join(".codex"));
        let path = native.join("hooks.json");
        if path.is_file() {
            crate::adapters::read_hook_file(&path)?;
        }
    }
    Ok(())
}

fn launch_config(plan: &Plan) -> Result<DocumentMut> {
    let mut doc = match plan.base_config.as_ref() {
        Some(path) => fs::read_to_string(path)?
            .parse::<DocumentMut>()
            .with_context(|| format!("Parsing {}", path.display()))?,
        None => DocumentMut::new(),
    };
    if doc.get("profile").is_some() {
        bail!(
            "Codex 0.180.0 does not support the legacy profile setting; use native --profile instead"
        );
    }
    if let Some(path) = &plan.base_config {
        let base = path
            .parent()
            .context("Codex config has no parent directory")?;
        resolve_config_paths(&mut doc, base)?;
    }
    if plan.manage_hooks
        && let Some(hooks) = doc.get_mut("hooks").and_then(Item::as_table_like_mut)
    {
        let keys: Vec<_> = hooks.iter().map(|(key, _)| key.to_owned()).collect();
        for key in keys {
            if key != "state" {
                hooks.remove(&key);
            }
        }
    }
    if let Some(model) = &plan.model_id {
        doc["model"] = value(model.as_str());
    }
    if let Some(provider) = &plan.provider {
        doc["model_provider"] = value(provider.as_str());
        if provider.starts_with("amazon-bedrock")
            && let Some(region) = &plan.region
        {
            let providers = toml_table(&mut doc["model_providers"], "model_providers")?;
            let provider = providers.entry(provider).or_insert(Item::None);
            let provider = toml_table(provider, "model provider")?;
            let aws = provider.entry("aws").or_insert(Item::None);
            toml_table(aws, "model provider aws")?.insert("region", value(region.as_str()));
        }
    }
    if !plan.credentials.is_empty() {
        toml_table(&mut doc["features"], "features")?.insert("shell_snapshot", value(false));
    }
    if plan.manage_hooks && !plan.hooks.is_empty() {
        toml_table(&mut doc["features"], "features")?.insert("hooks", value(true));
    }
    Ok(doc)
}

// These are the AbsolutePathBuf fields in the pinned Codex 0.180.0 config schema.
fn resolve_config_paths(doc: &mut DocumentMut, base: &Path) -> Result<()> {
    fn resolve(item: &mut Item, base: &Path, keys: &[&str]) -> Result<()> {
        let Some(table) = item.as_table_like_mut() else {
            return Ok(());
        };
        for key in keys {
            if let Some(item) = table.get_mut(key) {
                if let Some(path) = item.as_str() {
                    if !path.starts_with('~') && !Path::new(path).is_absolute() {
                        *item = value(base.join(path).to_string_lossy().as_ref());
                    }
                } else if let Some(array) = item.as_array_mut() {
                    for entry in array.iter_mut() {
                        if let Some(path) = entry.as_str()
                            && !path.starts_with('~')
                            && !Path::new(path).is_absolute()
                        {
                            *entry =
                                toml_edit::Value::from(base.join(path).to_string_lossy().as_ref());
                        }
                    }
                }
            }
        }
        Ok(())
    }
    let keys = [
        "model_instructions_file",
        "js_repl_node_path",
        "js_repl_node_module_dirs",
        "sqlite_home",
        "log_dir",
        "model_catalog_json",
        "experimental_compact_prompt_file",
    ];
    resolve(doc.as_item_mut(), base, &keys)?;
    if let Some(profiles) = doc.get_mut("profiles").and_then(Item::as_table_like_mut) {
        for (_, profile) in profiles.iter_mut() {
            resolve(profile, base, &keys)?;
        }
    }
    if let Some(agents) = doc.get_mut("agents").and_then(Item::as_table_like_mut) {
        for (_, agent) in agents.iter_mut() {
            resolve(agent, base, &["config_file"])?;
        }
    }
    Ok(())
}

pub fn prepare(cmd: &mut Command, plan: &Plan, run: &Path) -> Result<()> {
    let home = PathBuf::from(env::var_os("HOME").context("HOME is unset")?);
    let native = env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".codex"));
    if run == native {
        bail!("The Codex launch home must be private to this session");
    }
    let mut doc = launch_config(plan)?;
    // Codex follows these links when appending history and atomically replacing auth.
    fs::create_dir_all(&native)?;
    for name in ["auth.json", "history.jsonl"] {
        symlink(native.join(name), run.join(name))?;
    }
    // Keep installed extensions under their native owner.
    for name in [
        "agents",
        "plugins",
        ".credentials",
        "rules",
        "AGENTS.override.md",
    ] {
        link_existing(&native.join(name), &run.join(name))?;
    }
    if native.is_dir() {
        for entry in fs::read_dir(&native)? {
            let ent = entry?;
            if ent.file_name().to_string_lossy().ends_with(".config.toml") {
                link_existing(&ent.path(), &run.join(ent.file_name()))?;
            }
        }
    }
    let inherited = native.join("AGENTS.md");
    if plan.instructions.is_empty() {
        link_existing(&inherited, &run.join("AGENTS.md"))?;
    } else {
        let preferred = native.join("AGENTS.override.md");
        let source = if preferred.is_file() {
            &preferred
        } else {
            &inherited
        };
        let mut text = if source.is_file() {
            fs::read_to_string(source)?
        } else {
            String::new()
        };
        for profile in &plan.instructions {
            text.push_str("\n\n");
            text.push_str(&fs::read_to_string(&profile.path)?);
        }
        if preferred.exists() {
            fs::remove_file(run.join("AGENTS.override.md"))?;
        }
        fs::write(run.join("AGENTS.md"), text)?;
    }
    set_skills(&mut doc, plan, run, &native, &home)?;
    hooks(plan, &native, run)?;
    if !plan.manage_hooks && native.join("hooks.json").is_file() {
        inherit_hook_state(&mut doc, &native, run);
    }
    fs::write(run.join("config.toml"), doc.to_string())?;
    cmd.env("CODEX_HOME", run)
        .env(
            "CODEX_SQLITE_HOME",
            env::var_os("CODEX_SQLITE_HOME").unwrap_or(native.into_os_string()),
        )
        .arg("--no-daemon");
    Ok(())
}
