use anyhow::{Context, Result, bail};
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
};

const SKILLS: &[(&str, &str)] = &[
    (
        "kitrun-install-skill",
        include_str!("../assets/skills/kitrun-install-skill/SKILL.md"),
    ),
    (
        "kitrun-install-hook",
        include_str!("../assets/skills/kitrun-install-hook/SKILL.md"),
    ),
    (
        "kitrun-install-instruction",
        include_str!("../assets/skills/kitrun-install-instruction/SKILL.md"),
    ),
];

pub fn skill_dir(name: &str) -> Result<PathBuf> {
    if !SKILLS.iter().any(|(n, _)| *n == name) {
        bail!("Unknown built-in skill {name}");
    }
    let data = env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or(
        PathBuf::from(env::var_os("HOME").context("HOME is missing")?).join(".local/share"),
    );
    Ok(data
        .join("kitrun/builtin")
        .join(env!("CARGO_PKG_VERSION"))
        .join(name))
}

pub fn install() -> Result<()> {
    for &(name, content) in SKILLS {
        let dir = skill_dir(name)?;
        fs::create_dir_all(&dir)?;
        let dest = dir.join("SKILL.md");
        if fs::read(&dest).ok().as_deref() == Some(content.as_bytes()) {
            continue;
        }
        let tmp = dir.join(uuid::Uuid::new_v4().to_string());
        fs::write(&tmp, content)?;
        fs::rename(tmp, dest)?;
    }
    Ok(())
}

pub const PROFILE: &str = "kitrun-admin";

pub fn names() -> impl Iterator<Item = &'static str> {
    SKILLS.iter().map(|&(name, _)| name)
}

pub fn contains(name: &str) -> bool {
    names().any(|builtin| builtin == name)
}

pub fn source(name: &str) -> Result<crate::model::Source> {
    Ok(crate::model::Source {
        name: name.into(),
        path: skill_dir(name)?,
        origin: "built-in".into(),
    })
}

pub fn collision(name: &str, path: &Path) -> Result<()> {
    bail!(
        "embedded profile:{PROFILE} installer {name} conflicts with {}",
        path.display()
    );
}

pub fn check_root(root: &Path) -> Result<()> {
    fn visit(dir: &Path, ancestors: &mut BTreeSet<PathBuf>) -> Result<()> {
        if !dir.is_dir() {
            return Ok(());
        }
        let canonical = fs::canonicalize(dir)?;
        if !ancestors.insert(canonical.clone()) {
            return Ok(());
        }
        if dir.join("SKILL.md").is_file() {
            if let Some(name) = dir.file_name().and_then(|name| name.to_str())
                && contains(name)
            {
                collision(name, dir)?;
            }
            check_skill(dir)?;
        }
        for entry in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
            let path = entry?.path();
            if path.is_dir() {
                visit(&path, ancestors)?;
            }
        }
        ancestors.remove(&canonical);
        Ok(())
    }
    visit(root, &mut BTreeSet::new())
}

pub fn check_skill(dir: &Path) -> Result<()> {
    if let Some(name) = native_name(dir)?
        && contains(&name)
    {
        collision(&name, &dir.join("SKILL.md"))?;
    }
    Ok(())
}

pub fn native_name(dir: &Path) -> Result<Option<String>> {
    let file = dir.join("SKILL.md");
    if !file.is_file() {
        return Ok(None);
    }
    let document =
        fs::read_to_string(&file).with_context(|| format!("reading {}", file.display()))?;
    let mut lines = document.trim_start_matches('\u{feff}').lines();
    if !lines.next().is_some_and(|line| line.trim() == "---") {
        return Ok(None);
    }
    let mut frontmatter = String::new();
    let mut closed = false;
    for line in lines {
        if line.trim() == "---" {
            closed = true;
            break;
        }
        frontmatter.push_str(line);
        frontmatter.push('\n');
    }
    Ok(closed
        .then(|| serde_yaml::from_str::<serde_yaml::Value>(&frontmatter).ok())
        .flatten()
        .and_then(|value| {
            value
                .get("name")
                .and_then(|name| name.as_str())
                .map(str::to_owned)
        }))
}

pub fn stage(plan: &mut crate::model::Plan, run: &Path) -> Result<()> {
    for skill in plan
        .skills
        .iter_mut()
        .filter(|skill| skill.origin == "built-in")
    {
        let &(_, content) = SKILLS
            .iter()
            .find(|(name, _)| *name == skill.name)
            .context("Unknown embedded installer")?;
        let dir = run.join("embedded-skills").join(&skill.name);
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("SKILL.md"), content)?;
        skill.path = dir;
    }
    Ok(())
}
