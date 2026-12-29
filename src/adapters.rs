//! Native launch adapters. Unsupported isolation is rejected rather than silently
//! launching with personal content that the user asked to replace.
use crate::model::Plan;
use anyhow::{Context, Result, bail};
use std::{fs, path::Path, process::Command};

mod claude;
mod grok;
mod kimi;
mod opencode;
mod personal;
use personal::private_file;
pub(crate) use personal::{copy_skill, hooks, read_hook_file};

pub fn prepare(
    command: &mut Command,
    plan: &Plan,
    run_dir: &Path,
    resume_id: Option<&str>,
    new_id: Option<&str>,
) -> Result<()> {
    match plan.harness.as_str() {
        "claude" => claude::prepare(command, plan, run_dir, resume_id, new_id),
        "kimi" => kimi::prepare(command, plan, run_dir, resume_id),
        "grok" => grok::prepare(command, plan, run_dir, resume_id, new_id),
        "opencode" => opencode::prepare(command, plan, run_dir, resume_id, new_id),
        other => bail!("no native adapter for {other}"),
    }
}

pub(crate) fn validate(plan: &Plan, resume_id: Option<&str>) -> Result<()> {
    instructions(plan)?;
    for skill in &plan.skills {
        // Built-in skills may be installed after validation during a real launch.
        if skill.origin != "built-in" {
            fs::File::open(skill.path.join("SKILL.md"))
                .with_context(|| format!("reading skill {}", skill.path.display()))?;
        }
    }
    match plan.harness.as_str() {
        "codex" => crate::codex::validate(plan),
        "claude" => claude::validate(plan),
        "grok" => grok::validate(plan, resume_id),
        "kimi" => kimi::validate(plan, resume_id),
        "opencode" => opencode::validate(plan),
        other => bail!("no native adapter for {other}"),
    }
}

pub(crate) fn toml_table<'a>(
    item: &'a mut toml_edit::Item,
    key: &str,
) -> Result<&'a mut dyn toml_edit::TableLike> {
    if item.is_none() {
        *item = toml_edit::Item::Table(toml_edit::Table::new());
    }
    item.as_table_like_mut()
        .with_context(|| format!("{key} must be a TOML table"))
}

fn instructions(plan: &Plan) -> Result<String> {
    let mut parts = Vec::new();
    for source in &plan.instructions {
        parts.push(
            fs::read_to_string(&source.path)
                .with_context(|| format!("reading instruction {}", source.path.display()))?,
        );
    }
    Ok(parts.join("\n\n"))
}

fn link_skills(dir: &Path, sources: &[crate::model::Source]) -> Result<()> {
    use std::{collections::HashSet, os::unix::fs::symlink, path::Component};
    fs::create_dir(dir).with_context(|| format!("creating {}", dir.display()))?;
    let mut names = HashSet::new();
    for skill in sources {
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
        symlink(&source, dir.join(name))
            .with_context(|| format!("linking skill {}", skill.name))?;
    }
    Ok(())
}

fn write_private(path: &Path, content: &str) -> Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .and_then(|mut file| file.write_all(content.as_bytes()))
        .with_context(|| format!("writing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Selection, Source};
    use std::{collections::BTreeMap, path::PathBuf};

    fn plan(harness: &str) -> Plan {
        Plan {
            harness: harness.into(),
            cwd: PathBuf::new(),
            settings_path: PathBuf::new(),
            skills_dir: PathBuf::new(),
            profiles_dir: PathBuf::new(),
            base_config: None,
            target: None,
            provider: None,
            region: None,
            model_name: None,
            model_id: None,
            credentials: BTreeMap::new(),
            skills: vec![],
            shadowed_skills: vec![],
            grok_skill_ignores: Vec::new(),
            manage_skills: false,
            hooks: vec![],
            manage_hooks: false,
            instructions: vec![],
            selection: Selection::default(),
        }
    }
    fn args(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|s| s.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn native_identity_and_private_opencode_server() {
        let run =
            std::env::temp_dir().join(format!("kitrun-adapter-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&run).unwrap();
        for (harness, expected) in [
            (
                "claude",
                vec!["--system-prompt-snapshot", "off", "--resume", "old"],
            ),
            ("grok", vec!["--resume", "old"]),
            ("kimi", vec!["--session", "old"]),
            ("opencode", vec!["--standalone", "--session", "old"]),
        ] {
            let mut command = Command::new(harness);
            prepare(&mut command, &plan(harness), &run, Some("old"), Some("new")).unwrap();
            assert_eq!(args(&command), expected);
        }
        fs::remove_dir_all(run).unwrap();
        for harness in ["claude", "grok"] {
            let mut command = Command::new(harness);
            prepare(
                &mut command,
                &plan(harness),
                Path::new("."),
                None,
                Some("new"),
            )
            .unwrap();
            assert_eq!(args(&command), vec!["--session-id", "new"]);
        }
    }

    #[test]
    fn kimi_exposes_effective_skills_in_a_private_directory() {
        let dir =
            std::env::temp_dir().join(format!("kitrun-adapter-test-{}", uuid::Uuid::new_v4()));
        let source = dir.join("source");
        let run = dir.join("run");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir(&run).unwrap();
        fs::write(source.join("SKILL.md"), "fixture").unwrap();
        let mut p = plan("kimi");
        p.manage_skills = true;
        p.skills.push(Source {
            name: "fixture".into(),
            path: source,
            origin: "repository".into(),
        });
        let mut command = Command::new("kimi");
        prepare(&mut command, &p, &run, None, None).unwrap();
        assert_eq!(args(&command)[0], "--skills-dir");
        assert_eq!(
            fs::read_to_string(run.join("kimi-skills/fixture/SKILL.md")).unwrap(),
            "fixture"
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
