pub(crate) mod oauth;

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
fn inherit_hook_state(doc: &mut DocumentMut, original: &Path, staged: &Path) {
    let Some(state) = doc
        .get_mut("hooks")
        .and_then(|item| item.get_mut("state"))
        .and_then(Item::as_table_like_mut)
    else {
        return;
    };
    let source = format!("{}:", original.display());
    let aliases: Vec<_> = state
        .iter()
        .filter_map(|(key, item)| {
            key.strip_prefix(&source)
                .map(|suffix| (format!("{}:{suffix}", staged.display()), item.clone()))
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
        resolve_config_paths(&mut doc, base);
    }
    if plan.manage_hooks {
        remove_hook_events(&mut doc);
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

fn remove_hook_events(doc: &mut DocumentMut) {
    if let Some(hooks) = doc.get_mut("hooks").and_then(Item::as_table_like_mut) {
        for event in [
            "Interrupt",
            "PermissionRequest",
            "PostCompact",
            "PostModelRequest",
            "PostToolUse",
            "PreCompact",
            "PreModelRequest",
            "PreToolUse",
            "SessionEnd",
            "SessionStart",
            "Stop",
            "SubagentStart",
            "SubagentStop",
            "UserPromptSubmit",
        ] {
            hooks.remove(event);
        }
    }
}

// Paths resolved by the pinned Codex schema, plus MCP stdio cwd, which is
// path-typed but represented by a legacy string in the schema.
fn resolve_config_paths(doc: &mut DocumentMut, base: &Path) {
    fn resolve_value(value: &mut toml_edit::Value, base: &Path) {
        if let Some(path) = value.as_str()
            && !Path::new(path).is_absolute()
            && !path.starts_with('~')
        {
            *value = toml_edit::Value::from(base.join(path).to_string_lossy().as_ref());
        }
    }

    fn resolve(item: &mut Item, base: &Path, route: &[&str]) {
        let Some((key, tail)) = route.split_first() else {
            if let Some(value) = item.as_value_mut() {
                if let Some(array) = value.as_array_mut() {
                    for entry in array.iter_mut() {
                        resolve_value(entry, base);
                    }
                } else {
                    resolve_value(value, base);
                }
            }
            return;
        };
        if *key == "*" {
            if let Some(table) = item.as_table_like_mut() {
                for (_, entry) in table.iter_mut() {
                    resolve(entry, base, tail);
                }
            } else if let Some(entries) = item.as_array_of_tables_mut() {
                for entry in entries.iter_mut() {
                    let mut wrapped = Item::Table(std::mem::take(entry));
                    resolve(&mut wrapped, base, tail);
                    *entry = wrapped.into_table().expect("preserved table type");
                }
            } else if let Some(entries) = item.as_array_mut() {
                for entry in entries.iter_mut() {
                    let mut wrapped = Item::Value(entry.clone());
                    resolve(&mut wrapped, base, tail);
                    *entry = wrapped.into_value().expect("preserved value type");
                }
            }
        } else if let Some(next) = item
            .as_table_like_mut()
            .and_then(|table| table.get_mut(key))
        {
            resolve(next, base, tail);
        }
    }

    let item = doc.as_item_mut();
    for key in [
        "model_instructions_file",
        "js_repl_node_path",
        "js_repl_node_module_dirs",
        "sqlite_home",
        "log_dir",
        "model_catalog_json",
        "experimental_compact_prompt_file",
    ] {
        resolve(item, base, &[key]);
        resolve(item, base, &["profiles", "*", key]);
    }
    for route in [
        &["agents", "*", "config_file"][..],
        &["mcp_servers", "*", "cwd"],
        &["model_providers", "*", "auth", "cwd"],
        &["sandbox_workspace_write", "writable_roots"],
        &["skills", "config", "*", "path"],
    ] {
        resolve(item, base, route);
    }
    for exporter in ["exporter", "metrics_exporter", "trace_exporter"] {
        for protocol in ["otlp-grpc", "otlp-http"] {
            for field in ["ca-certificate", "client-certificate", "client-private-key"] {
                resolve(item, base, &["otel", exporter, protocol, "tls", field]);
            }
        }
    }
}

pub fn prepare(cmd: &mut Command, plan: &Plan, run: &Path) -> Result<()> {
    let home = PathBuf::from(env::var_os("HOME").context("HOME is unset")?);
    let explicit_home = crate::config::env_path("CODEX_HOME");
    let native_path = explicit_home.clone().unwrap_or_else(|| home.join(".codex"));
    let run = fs::canonicalize(run)?;
    let mut doc = launch_config(plan)?;
    // Codex follows these links when appending history and atomically replacing auth.
    fs::create_dir_all(&native_path)?;
    let native = fs::canonicalize(&native_path)?;
    // Native Codex canonicalizes an explicit CODEX_HOME, but keeps the
    // default home and individual config filenames as lexical paths.
    let hook_home = if explicit_home.is_some() {
        &native
    } else {
        &native_path
    };
    let hook_base = plan.base_config.as_ref().map(|base| {
        if base == &native_path.join("config.toml") {
            hook_home.join("config.toml")
        } else {
            base.clone()
        }
    });
    let hook_json = hook_home.join("hooks.json");
    if run == native {
        bail!("The Codex launch home must be private to this session");
    }
    oauth::stage(&native, &run).context("Preparing the Codex MCP OAuth store")?;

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
    for entry in fs::read_dir(&native)? {
        let entry = entry?;
        if !entry
            .file_name()
            .to_string_lossy()
            .ends_with(".config.toml")
        {
            continue;
        }
        let original = entry.path();
        let staged = run.join(entry.file_name());
        let parsed = fs::read_to_string(&original)
            .ok()
            .and_then(|contents| contents.parse::<DocumentMut>().ok());
        if let Some(mut profile) = parsed {
            resolve_config_paths(&mut profile, &native);
            if plan.manage_hooks {
                remove_hook_events(&mut profile);
            } else {
                let hook_profile = hook_home.join(entry.file_name());
                inherit_hook_state(&mut profile, &hook_profile, &staged);
                inherit_hook_state(&mut doc, &hook_profile, &staged);
                if let Some(base) = &hook_base {
                    inherit_hook_state(&mut profile, base, &run.join("config.toml"));
                }
                if hook_json.is_file() {
                    inherit_hook_state(&mut profile, &hook_json, &run.join("hooks.json"));
                }
            }
            fs::write(staged, profile.to_string())?;
        } else {
            // Preserve native handling of unreadable or invalid profiles if selected.
            link_existing(&original, &staged)?;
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
    set_skills(&mut doc, plan, &run, &native, &home)?;
    hooks(plan, &native, &run)?;
    if !plan.manage_hooks {
        if hook_json.is_file() {
            inherit_hook_state(&mut doc, &hook_json, &run.join("hooks.json"));
        }
        if let Some(base) = &hook_base {
            inherit_hook_state(&mut doc, base, &run.join("config.toml"));
        }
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
