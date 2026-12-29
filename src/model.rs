use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Selection {
    pub skills: Option<Vec<String>>,
    pub hooks: Option<Vec<String>>,
    pub instructions: Vec<String>,
    pub ignore_repo_skills: bool,
    pub target: Option<String>,
    pub model: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Source {
    pub name: String,
    pub path: PathBuf,
    pub origin: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Helper {
    pub command: PathBuf,
    #[serde(skip_serializing)]
    pub args: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub harness: String,
    pub cwd: PathBuf,
    pub settings_path: PathBuf,
    pub skills_dir: PathBuf,
    pub profiles_dir: PathBuf,
    pub base_config: Option<PathBuf>,
    pub target: Option<String>,
    pub provider: Option<String>,
    pub region: Option<String>,
    pub model_name: Option<String>,
    pub model_id: Option<String>,
    pub credentials: BTreeMap<String, Helper>,
    pub skills: Vec<Source>,
    pub shadowed_skills: Vec<Source>,
    pub manage_skills: bool,
    #[serde(skip)]
    pub grok_skill_ignores: Vec<PathBuf>,
    pub hooks: Vec<Source>,
    pub manage_hooks: bool,
    pub instructions: Vec<Source>,
    pub selection: Selection,
}

pub const HARNESSES: [&str; 5] = ["codex", "claude", "kimi", "grok", "opencode"];
