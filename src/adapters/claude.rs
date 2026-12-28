use super::{instructions, unsupported_content};
use crate::model::Plan;
use anyhow::{Result, bail};
use std::process::Command;

pub(super) fn prepare(
    command: &mut Command,
    plan: &Plan,
    resume_id: Option<&str>,
    new_id: Option<&str>,
) -> Result<()> {
    unsupported_content(plan, "claude")?;
    if let Some(provider) = &plan.provider {
        if provider != "amazon-bedrock-runtime" {
            bail!("claude target provider {provider} is not yet supported");
        }
        command.env("CLAUDE_CODE_USE_BEDROCK", "1");
        if let Some(region) = &plan.region {
            command.env("AWS_REGION", region);
        }
    } else if plan.target.is_some() {
        bail!("claude target is missing a supported provider");
    }
    if let Some(model) = &plan.model_id {
        command.args(["--model", model]);
    }
    if let Some(path) = &plan.base_config {
        command.arg("--settings").arg(path);
    }
    let text = instructions(plan)?;
    if !text.is_empty() {
        command.args([
            "--append-system-prompt",
            &text,
            "--system-prompt-snapshot",
            "off",
        ]);
    }
    if let Some(id) = resume_id {
        command.args(["--resume", id]);
    } else if let Some(id) = new_id {
        command.args(["--session-id", id]);
    }
    Ok(())
}
