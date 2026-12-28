use anyhow::{Context, Result, bail};
use std::{env, fs, path::PathBuf};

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
