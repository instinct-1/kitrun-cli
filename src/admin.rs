use crate::content_index::{ContentIndex, ContentKind};
use anyhow::{Context, Result, bail};
use std::{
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
    let index = ContentIndex::discover(root, ContentKind::Skill)?;
    for relative in index.paths() {
        let dir = root.join(relative);
        let basename = relative.rsplit('/').next().unwrap();
        if contains(basename) {
            collision(basename, &dir)?;
        }
        let file = dir.join("SKILL.md");
        if !file.is_file() {
            continue;
        }
        let document =
            fs::read_to_string(&file).with_context(|| format!("reading {}", file.display()))?;
        let mut lines = document.trim_start_matches('\u{feff}').lines();
        if lines.next().is_some_and(|line| line.trim() == "---") {
            for line in lines.take_while(|line| line.trim() != "---") {
                // Include native names declared in front matter, even when
                // the directory uses a different name.
                if let Some(value) = line.strip_prefix("name:") {
                    let name = value
                        .split_ascii_whitespace()
                        .next()
                        .unwrap_or("")
                        .trim_matches(['"', '\'']);
                    if contains(name) {
                        collision(name, &file)?;
                    }
                }
            }
        }
    }
    Ok(())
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
