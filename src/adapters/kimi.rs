use super::unsupported_target;
use crate::model::Plan;
use anyhow::{Context, Result, bail};
use std::{
    collections::HashSet,
    fs,
    path::{Component, Path},
    process::Command,
};

pub(super) fn prepare(
    command: &mut Command,
    plan: &Plan,
    run_dir: &Path,
    resume_id: Option<&str>,
) -> Result<()> {
    unsupported_target(plan, "kimi")?;
    if plan.base_config.is_some() {
        bail!("kimi alternate base configuration is not yet supported");
    }
    if plan.manage_hooks {
        bail!("kimi selective hook isolation is not yet supported");
    }
    if !plan.instructions.is_empty() {
        bail!("kimi instruction profiles are not yet supported on resume");
    }
    if plan.selection.ignore_repo_skills && !plan.manage_skills {
        bail!("kimi repository skill exclusion requires an explicit effective skill set");
    }
    if plan.manage_skills {
        let dir = run_dir.join("kimi-skills");
        fs::create_dir(&dir).with_context(|| format!("creating {}", dir.display()))?;
        let mut names = HashSet::new();
        for skill in &plan.skills {
            let name = Path::new(&skill.name);
            if !matches!(
                (name.components().next(), name.components().nth(1)),
                (Some(Component::Normal(_)), None)
            ) {
                bail!("invalid skill name: {}", skill.name);
            }
            if !names.insert(&skill.name) {
                bail!("duplicate effective skill: {}", skill.name);
            }
            let source = fs::canonicalize(&skill.path)
                .with_context(|| format!("resolving skill {}", skill.path.display()))?;
            if !source.join("SKILL.md").is_file() {
                bail!("skill lacks SKILL.md: {}", source.display());
            }
            #[cfg(unix)]
            std::os::unix::fs::symlink(&source, dir.join(name))
                .with_context(|| format!("linking skill {}", skill.name))?;
        }
        command.arg("--skills-dir").arg(dir);
    }
    if let Some(id) = resume_id {
        command.args(["--session", id]);
    }
    Ok(())
}
