use crate::model::Source;
use anyhow::{Context, Result};
use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path, PathBuf},
};
use toml_edit::DocumentMut;

pub(crate) fn read_config(path: Option<&Path>) -> Result<DocumentMut> {
    match path {
        Some(path) => fs::read_to_string(path)?
            .parse::<DocumentMut>()
            .with_context(|| format!("parsing Grok base configuration {}", path.display())),
        None => Ok(DocumentMut::new()),
    }
}

pub(crate) struct Root {
    pub raw: String,
    path: PathBuf,
    repository: bool,
}

pub(crate) fn paths(
    config: &DocumentMut,
    cwd: &Path,
    home: &Path,
    replace_personal: bool,
    ignore_repository: bool,
) -> Result<Vec<Root>> {
    let mut result = Vec::new();
    let Some(paths) = config
        .get("skills")
        .and_then(|v| v.get("paths"))
        .and_then(|v| v.as_array())
    else {
        return Ok(result);
    };
    let cwd = cwd.canonicalize()?;
    let root = crate::history::worktree(&cwd)?;
    for item in paths {
        let raw = item.as_str().context("Grok skill paths must be strings")?;
        let path = expand(raw, &cwd, home);
        let repository = resolve_skill_path(&path)?.starts_with(&root);
        if (repository && !ignore_repository) || (!repository && !replace_personal) {
            result.push(Root {
                raw: raw.into(),
                path,
                repository,
            });
        }
    }
    Ok(result)
}

pub(crate) fn ignores(config: &DocumentMut, cwd: &Path, home: &Path) -> Result<Vec<PathBuf>> {
    config
        .get("skills")
        .and_then(|v| v.get("ignore"))
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .map(|item| {
            let raw = item
                .as_str()
                .context("Grok skill ignores must be strings")?;
            resolve_skill_path(&expand(raw, cwd, home))
        })
        .collect()
}

pub(crate) fn ignored(path: &Path, ignores: &[PathBuf]) -> Result<bool> {
    if ignores.is_empty() {
        return Ok(false);
    }
    let path = path.canonicalize()?;
    Ok(ignores.iter().any(|ignore| path.starts_with(ignore)))
}

pub(crate) fn scope_ignores(plan: &crate::model::Plan, home: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = BTreeSet::new();
    let mut exclude_vendor = |scope: &Path, vendor: &str| {
        for folder in ["commands", "skills"] {
            let root = scope.join(vendor).join(folder);
            paths.extend(escaping_manifests(&root));
            paths.insert(root);
        }
    };
    if plan.selection.skills.is_some() {
        for vendor in [".agents", ".claude", ".cursor", ".codex"] {
            exclude_vendor(home, vendor);
        }
    }
    if plan.selection.ignore_repo_skills {
        let root = crate::history::worktree(&plan.cwd)?;
        for ancestor in plan.cwd.ancestors().take_while(|p| p.starts_with(&root)) {
            for vendor in [".agents", ".claude", ".cursor", ".grok", ".codex"] {
                exclude_vendor(ancestor, vendor);
            }
        }
    }
    paths.extend(plan.shadowed_skills.iter().map(|s| s.path.clone()));
    // Native path ignores apply to every spelling of the same file.
    let exclusions: Vec<_> = paths
        .iter()
        .filter_map(|path| path.canonicalize().ok().map(|resolved| (path, resolved)))
        .collect();
    for skill in &plan.skills {
        if skill.origin == "repository"
            || (skill.origin == "native" && plan.selection.skills.is_none())
        {
            let manifest = skill.path.join("SKILL.md").canonicalize()?;
            if let Some((excluded, _)) = exclusions
                .iter()
                .find(|(_, path)| manifest.starts_with(path))
            {
                anyhow::bail!(
                    "Grok cannot preserve {} skill {} at {} while excluding {}: the native paths overlap",
                    skill.origin,
                    skill.name,
                    skill.path.display(),
                    excluded.display()
                );
            }
        }
    }
    Ok(paths.into_iter().collect())
}

fn escaping_manifests(root: &Path) -> BTreeSet<PathBuf> {
    let commands = root.ends_with("commands");
    let Ok(root) = root.canonicalize() else {
        return BTreeSet::new();
    };
    let mut escapes = BTreeSet::new();
    let mut visited = BTreeSet::new();
    let mut pending = vec![root.clone()];
    while let Some(path) = pending.pop() {
        let Ok(resolved) = path.canonicalize() else {
            continue;
        };
        if resolved.is_dir() && visited.insert(resolved.clone()) {
            if let Ok(entries) = fs::read_dir(resolved) {
                pending.extend(entries.flatten().map(|entry| entry.path()));
            }
        } else if (path.file_name().is_some_and(|name| name == "SKILL.md")
            || (commands && path.extension().is_some_and(|extension| extension == "md")))
            && resolved.is_file()
            && !resolved.starts_with(&root)
        {
            escapes.insert(resolved);
        }
    }
    escapes
}

pub(crate) fn discover(
    roots: &[Root],
    personal_roots: &[PathBuf],
    ignores: &[PathBuf],
) -> Result<Vec<Source>> {
    let mut seen = BTreeSet::new();
    let mut skills = Vec::new();
    let roots = roots
        .iter()
        .map(|root| (&root.path, root.repository))
        .chain(personal_roots.iter().map(|root| (root, false)));
    for (root, repository) in roots {
        let mut pending = vec![root.clone()];
        let mut visited = BTreeSet::new();
        while let Some(path) = pending.pop() {
            if !ignores.is_empty() && path.exists() && ignored(&path, ignores)? {
                continue;
            }
            if path.is_dir() {
                if !visited.insert(path.canonicalize()?) {
                    continue;
                }
                let mut children = Vec::new();
                for entry in fs::read_dir(&path)
                    .with_context(|| format!("reading Grok skill path {}", path.display()))?
                {
                    children.push(entry?.path());
                }
                children.sort();
                pending.extend(children.into_iter().rev());
            } else if path.file_name().is_some_and(|name| name == "SKILL.md")
                && path.is_file()
                && seen.insert(path.canonicalize()?)
            {
                let dir = path
                    .parent()
                    .context("Grok skill manifest has no directory")?;
                let folder = dir.file_name().unwrap_or_default().to_string_lossy();
                let name = native_name(dir, &folder)?;
                skills.push(Source {
                    name,
                    path: dir.to_path_buf(),
                    origin: if repository { "repository" } else { "native" }.into(),
                });
            }
        }
    }
    Ok(skills)
}

pub(crate) fn matches(skill: &Source, name: &str) -> bool {
    skill.name == name || skill.path.file_name().is_some_and(|folder| folder == name)
}

pub(crate) fn native_name(dir: &Path, fallback: &str) -> Result<String> {
    let name = crate::admin::native_name(dir)?
        .map(|name| normalize_name(&name))
        .filter(|name| !name.is_empty());
    Ok(name.unwrap_or_else(|| normalize_name(fallback)))
}

fn normalize_name(name: &str) -> String {
    name.split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_ascii_lowercase()
}

fn expand(raw: &str, cwd: &Path, home: &Path) -> PathBuf {
    if raw == "~" {
        home.to_path_buf()
    } else if let Some(rest) = raw.strip_prefix("~/") {
        home.join(rest)
    } else {
        cwd.join(raw)
    }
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
