use super::{instructions, unsupported_content, unsupported_target};
use crate::model::Plan;
use anyhow::{Result, bail};
use std::process::Command;

pub(super) fn prepare(
    command: &mut Command,
    plan: &Plan,
    resume_id: Option<&str>,
    new_id: Option<&str>,
) -> Result<()> {
    unsupported_content(plan, "grok")?;
    unsupported_target(plan, "grok")?;
    if plan.base_config.is_some() {
        bail!("grok alternate base configuration is not yet supported");
    }
    let text = instructions(plan)?;
    if !text.is_empty() {
        command.args(["--rules", &text]);
    }
    if let Some(id) = resume_id {
        command.args(["--resume", id]);
    } else if let Some(id) = new_id {
        command.args(["--session-id", id]);
    }
    Ok(())
}
