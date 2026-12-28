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
use personal::{copy_skill, hooks, private_file};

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
        "opencode" => opencode::prepare(command, plan, resume_id),
        other => bail!("no native adapter for {other}"),
    }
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

fn unsupported_content(plan: &Plan, harness: &str) -> Result<()> {
    if plan.manage_skills || plan.selection.ignore_repo_skills {
        bail!("{harness} selective skill isolation is not yet supported");
    }
    if plan.manage_hooks {
        bail!("{harness} selective hook isolation is not yet supported");
    }
    Ok(())
}

fn unsupported_target(plan: &Plan, harness: &str) -> Result<()> {
    if plan.target.is_some()
        || plan.provider.is_some()
        || plan.region.is_some()
        || plan.model_id.is_some()
    {
        bail!("{harness} target configuration is not yet supported safely");
    }
    Ok(())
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
            prepare(
                &mut command,
                &plan(harness),
                Path::new("."),
                Some("old"),
                Some("new"),
            )
            .unwrap();
            assert_eq!(args(&command), expected);
        }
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
    fn unsupported_selections_fail_closed() {
        for harness in ["opencode"] {
            let mut p = plan(harness);
            p.manage_skills = true;
            assert!(prepare(&mut Command::new(harness), &p, Path::new("."), None, None).is_err());
            p.manage_skills = false;
            p.manage_hooks = true;
            assert!(prepare(&mut Command::new(harness), &p, Path::new("."), None, None).is_err());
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
