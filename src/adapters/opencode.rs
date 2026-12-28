use super::{unsupported_content, unsupported_target};
use crate::model::Plan;
use anyhow::{Result, bail};
use std::process::Command;

pub(super) fn prepare(command: &mut Command, plan: &Plan, resume_id: Option<&str>) -> Result<()> {
    unsupported_content(plan, "opencode")?;
    unsupported_target(plan, "opencode")?;
    if plan.base_config.is_some() {
        bail!("opencode alternate base configuration is not yet supported");
    }
    if !plan.instructions.is_empty() {
        bail!("opencode instruction profiles are not yet supported");
    }
    command.arg("--standalone");
    if let Some(id) = resume_id {
        command.args(["--session", id]);
    }
    Ok(())
}
