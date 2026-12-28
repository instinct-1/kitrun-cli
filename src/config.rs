use crate::model::{HARNESSES, Helper, Plan, Selection, Source};
use anyhow::{Context, Result, anyhow, bail};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Settings {
    skills_dir: Option<String>,
    profiles_dir: Option<String>,
    standing_instructions: Vec<String>,
    credential_helpers: BTreeMap<String, HelperConfig>,
    harnesses: BTreeMap<String, HarnessConfig>,
    targets: BTreeMap<String, Target>,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct HarnessConfig {
    default_target: Option<String>,
    model: Option<String>,
    skills: Option<Vec<String>>,
    hooks: Option<Vec<String>>,
    instructions: Vec<String>,
    base_config: Option<String>,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Target {
    provider: Option<String>,
    region: Option<String>,
    harnesses: BTreeMap<String, TargetHarness>,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct TargetHarness {
    default_model: Option<String>,
    models: BTreeMap<String, String>,
    env: BTreeMap<String, Binding>,
}
#[derive(Deserialize)]
struct Binding {
    helper: String,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct HelperConfig {
    command: String,
    args: Vec<String>,
}

pub(crate) fn home() -> Result<PathBuf> {
    env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| anyhow!("HOME is unset or empty"))
}
pub fn settings_path() -> Result<PathBuf> {
    Ok(home()?.join(".config/kitrun/settings.jsonc"))
}

pub fn init(profiles_dir: Option<&Path>) -> Result<()> {
    let path = settings_path()?;
    if path.exists() {
        bail!(
            "{} already exists; settings were not changed",
            path.display()
        );
    }
    let base = path.parent().unwrap();
    let profiles = profiles_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| base.join("profiles"));
    let profiles = if profiles.is_absolute() {
        profiles
    } else {
        env::current_dir()?.join(profiles)
    };
    fs::create_dir_all(base.join("skills"))?;
    for dir in ["skills", "hooks", "instructions"] {
        fs::create_dir_all(profiles.join(dir))?;
    }
    let profile_value = if profiles_dir.is_some() {
        profiles.to_string_lossy().into_owned()
    } else {
        "profiles".into()
    };
    let settings = serde_json::json!({"skillsDir": "skills", "profilesDir": profile_value});
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    use std::io::Write;
    writeln!(
        options.open(&path)?,
        "{}",
        serde_json::to_string_pretty(&settings)?
    )?;
    for harness in HARNESSES {
        let installed = env::var_os("PATH")
            .is_some_and(|p| env::split_paths(&p).any(|d| d.join(harness).is_file()));
        let native = native_base(harness)?;
        println!(
            "{harness}: {}{}",
            if installed { "installed" } else { "not found" },
            native
                .map(|p| format!(", native configuration: {}", p.display()))
                .unwrap_or_default()
        );
    }
    println!("Created {}", path.display());
    Ok(())
}

// Strip comments and trailing commas without modifying quoted strings.
fn jsonc(text: &str) -> Result<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    let mut string = false;
    let mut escape = false;
    while i < bytes.len() {
        let b = bytes[i];
        if string {
            out.push(b);
            if escape {
                escape = false;
            } else if b == b'\\' {
                escape = true;
            } else if b == b'"' {
                string = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            string = true;
            out.push(b);
            i += 1;
        } else if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            out.push(b' ');
        } else if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            if i + 1 >= bytes.len() {
                bail!("unterminated JSONC comment");
            }
            i += 2;
            out.push(b' ');
        } else {
            out.push(b);
            i += 1;
        }
    }
    let mut clean = Vec::with_capacity(out.len());
    let mut in_string = false;
    let mut escaped = false;
    for (i, b) in out.iter().copied().enumerate() {
        if in_string {
            clean.push(b);
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        if b == b'"' {
            in_string = true;
        }
        if b == b','
            && out[i + 1..]
                .iter()
                .copied()
                .find(|v| !v.is_ascii_whitespace())
                .is_some_and(|v| v == b']' || v == b'}')
        {
            continue;
        }
        clean.push(b);
    }
    Ok(String::from_utf8(clean)?)
}
pub(crate) fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T> {
    let data = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&jsonc(&data)?).with_context(|| format!("parsing {}", path.display()))
}
fn path_value(value: &str, field: &str, base: &Path) -> Result<PathBuf> {
    let mut result = String::new();
    let mut chars = value.chars().peekable();
    if value == "~" || value.starts_with("~/") {
        result.push_str(&home()?.to_string_lossy());
        chars.next();
    }
    while let Some(c) = chars.next() {
        if c != '$' {
            result.push(c);
            continue;
        }
        let name = if chars.peek() == Some(&'{') {
            chars.next();
            let mut n = String::new();
            loop {
                match chars.next() {
                    Some('}') => break,
                    Some(c) => n.push(c),
                    None => bail!("unterminated variable in {field}"),
                }
            }
            n
        } else {
            let mut n = String::new();
            while chars
                .peek()
                .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
            {
                n.push(chars.next().unwrap());
            }
            n
        };
        if name.is_empty() {
            bail!("empty variable in {field}");
        }
        let v = env::var(&name)
            .ok()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| anyhow!("{field}: environment variable {name} is unset or empty"))?;
        result.push_str(&v);
    }
    let p = PathBuf::from(result);
    Ok(if p.is_absolute() { p } else { base.join(p) })
}
fn valid_name(name: &str) -> Result<()> {
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\']) {
        bail!("invalid selection name {name:?}");
    }
    Ok(())
}
fn names(items: &[String]) -> Vec<String> {
    items
        .iter()
        .flat_map(|s| s.split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}
pub(crate) fn env_path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

pub(crate) fn claude_home() -> Result<PathBuf> {
    Ok(env_path("CLAUDE_CONFIG_DIR").unwrap_or(home()?.join(".claude")))
}

pub(crate) fn kimi_home() -> Result<PathBuf> {
    Ok(env_path("KIMI_CODE_HOME").unwrap_or(home()?.join(".kimi-code")))
}

pub(crate) fn grok_home() -> Result<PathBuf> {
    Ok(env_path("GROK_HOME").unwrap_or(home()?.join(".grok")))
}

fn opencode_config_dir() -> Result<PathBuf> {
    Ok(env_path("OPENCODE_CONFIG_DIR").unwrap_or(
        env_path("XDG_CONFIG_HOME")
            .unwrap_or(home()?.join(".config"))
            .join("opencode"),
    ))
}

fn native_base(harness: &str) -> Result<Option<PathBuf>> {
    let h = home()?;
    let candidates = match harness {
        "codex" => vec![
            env_path("CODEX_HOME")
                .unwrap_or(h.join(".codex"))
                .join("config.toml"),
        ],
        "claude" => vec![claude_home()?.join("settings.json")],
        "kimi" => vec![kimi_home()?.join("config.toml")],
        "grok" => vec![grok_home()?.join("config.toml")],
        "opencode" => {
            let root = opencode_config_dir()?;
            env_path("OPENCODE_CONFIG")
                .into_iter()
                .chain([root.join("opencode.jsonc"), root.join("opencode.json")])
                .collect()
        }
        _ => return Ok(None),
    };
    Ok(candidates.into_iter().find(|p| p.is_file()))
}

fn native_skill_roots(harness: &str) -> Result<Vec<PathBuf>> {
    let h = home()?;
    Ok(match harness {
        "codex" => vec![
            env_path("CODEX_HOME")
                .unwrap_or(h.join(".codex"))
                .join("skills"),
            h.join(".agents/skills"),
        ],
        "claude" => vec![claude_home()?.join("skills"), h.join(".agents/skills")],
        "kimi" => vec![kimi_home()?.join("skills"), h.join(".agents/skills")],
        "grok" => vec![
            grok_home()?.join("skills"),
            h.join(".claude/skills"),
            h.join(".agents/skills"),
        ],
        "opencode" => vec![
            opencode_config_dir()?.join("skills"),
            h.join(".claude/skills"),
            h.join(".agents/skills"),
        ],
        _ => vec![],
    })
}
fn add_skill(
    map: &mut BTreeMap<String, Source>,
    name: &str,
    path: PathBuf,
    origin: &str,
) -> Result<()> {
    if !path.join("SKILL.md").is_file() {
        bail!(
            "skill {name} is incomplete: {} has no SKILL.md",
            path.display()
        );
    }
    map.insert(
        name.to_owned(),
        Source {
            name: name.into(),
            path,
            origin: origin.into(),
        },
    );
    Ok(())
}
fn list_skills(root: &Path) -> Result<Vec<(String, PathBuf)>> {
    if !root.is_dir() {
        return Ok(vec![]);
    }
    let mut entries = Vec::new();
    for e in fs::read_dir(root).with_context(|| format!("reading {}", root.display()))? {
        let e = e?;
        let path = e.path();
        if path.is_dir() && path.join("SKILL.md").is_file() {
            entries.push((e.file_name().to_string_lossy().into_owned(), path));
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(entries)
}

pub fn resolve(harness: &str, cwd: &Path, selection: &Selection) -> Result<Plan> {
    if !HARNESSES.contains(&harness) {
        bail!("unsupported harness {harness}");
    }
    let settings_path = settings_path()?;
    if !settings_path.is_file() {
        bail!("Kitrun is not configured; run kitrun init");
    }
    let settings: Settings = read_json(&settings_path)?;
    let base = settings_path.parent().unwrap();
    let skills_dir = path_value(
        settings
            .skills_dir
            .as_deref()
            .ok_or_else(|| anyhow!("missing skillsDir"))?,
        "skillsDir",
        base,
    )?;
    let profiles_dir = path_value(
        settings
            .profiles_dir
            .as_deref()
            .ok_or_else(|| anyhow!("missing profilesDir"))?,
        "profilesDir",
        base,
    )?;
    let default = HarnessConfig::default();
    let hc = settings.harnesses.get(harness).unwrap_or(&default);
    let base_config = match &hc.base_config {
        Some(p) => {
            let p = path_value(p, "baseConfig", base)?;
            if !p.is_file() {
                bail!("baseConfig does not exist: {}", p.display());
            }
            Some(p)
        }
        None => native_base(harness)?,
    };
    let target = selection
        .target
        .clone()
        .or_else(|| hc.default_target.clone());
    let model_name = selection.model.clone().or_else(|| hc.model.clone());
    let (provider, region, model_name, model_id, credentials) = if let Some(ref target_name) =
        target
    {
        let t = settings
            .targets
            .get(target_name)
            .ok_or_else(|| anyhow!("unknown target {target_name}"))?;
        let th = t
            .harnesses
            .get(harness)
            .ok_or_else(|| anyhow!("target {target_name} does not support {harness}"))?;
        let model_name = model_name.or_else(|| th.default_model.clone());
        let model_id = match &model_name { Some(name) => Some(th.models.get(name).cloned().ok_or_else(|| anyhow!("model {name} is unavailable on target {target_name} for {harness}; available models: {}", th.models.keys().cloned().collect::<Vec<_>>().join(", ")))?), None => None };
        let mut credentials = BTreeMap::new();
        for (variable, binding) in &th.env {
            let helper = settings
                .credential_helpers
                .get(&binding.helper)
                .ok_or_else(|| {
                    anyhow!(
                        "unknown credential helper {} for {variable}",
                        binding.helper
                    )
                })?;
            if helper.command.is_empty() {
                bail!("empty command for helper {}", binding.helper);
            }
            credentials.insert(
                variable.clone(),
                Helper {
                    command: path_value(&helper.command, "command", base)?,
                    args: helper.args.clone(),
                },
            );
        }
        (
            t.provider.clone(),
            t.region.clone(),
            model_name,
            model_id,
            credentials,
        )
    } else {
        if model_name.is_some() {
            bail!(
                "a target is required to resolve model {}",
                model_name.unwrap()
            );
        }
        (None, None, None, None, BTreeMap::new())
    };
    let chosen_skills = selection.skills.clone().or_else(|| hc.skills.clone());
    let manage_skills = chosen_skills.is_some() || selection.ignore_repo_skills;
    let chosen_hooks = selection.hooks.clone().or_else(|| hc.hooks.clone());
    let manage_hooks = chosen_hooks.is_some();
    let mut selected = BTreeMap::new();
    let native_roots = native_skill_roots(harness)?;
    if let Some(ref choices) = chosen_skills {
        let mut expanded = Vec::new();
        for selector in names(choices) {
            let (kind, name) = if let Some(n) = selector.strip_prefix("skill:") {
                ("skill", n)
            } else if let Some(n) = selector.strip_prefix("profile:") {
                ("profile", n)
            } else {
                ("", selector.as_str())
            };
            valid_name(name)?;
            let profile = profiles_dir.join("skills").join(format!("{name}.jsonc"));
            let built_profile = name == "kitrun-admin";
            let personal = skills_dir.join(name).is_dir()
                || native_roots.iter().any(|r| r.join(name).is_dir())
                || name.starts_with("kitrun-install-");
            if kind.is_empty() && personal && (profile.is_file() || built_profile) {
                bail!("ambiguous {name}: use skill:{name} or profile:{name}");
            }
            if kind == "profile" || (kind.is_empty() && (profile.is_file() || built_profile)) {
                if built_profile && !profile.is_file() {
                    expanded.extend(
                        [
                            "kitrun-install-skill",
                            "kitrun-install-hook",
                            "kitrun-install-instruction",
                        ]
                        .map(str::to_owned),
                    );
                } else {
                    expanded.extend(read_json::<Vec<String>>(&profile)?);
                }
            } else {
                expanded.push(name.into());
            }
        }
        for name in names(&expanded) {
            valid_name(&name)?;
            if selected.contains_key(&name) {
                continue;
            }
            let root = skills_dir.join(&name);
            let variant = root.join(harness);
            if root.is_dir() {
                add_skill(
                    &mut selected,
                    &name,
                    if variant.exists() { variant } else { root },
                    "configured",
                )?;
            } else if let Some(p) = native_roots
                .iter()
                .map(|r| r.join(&name))
                .find(|p| p.is_dir())
            {
                add_skill(&mut selected, &name, p, "native")?;
            } else if [
                "kitrun-install-skill",
                "kitrun-install-hook",
                "kitrun-install-instruction",
            ]
            .contains(&name.as_str())
            {
                let p = crate::admin::skill_dir(&name)?;
                selected.insert(
                    name.clone(),
                    Source {
                        name,
                        path: p,
                        origin: "built-in".into(),
                    },
                );
            } else {
                bail!(
                    "skill {name} not found in {} or native skill directories",
                    skills_dir.display()
                );
            }
        }
    } else {
        for root in native_roots {
            for (name, path) in list_skills(&root)? {
                selected.entry(name.clone()).or_insert(Source {
                    name,
                    path,
                    origin: "native".into(),
                });
            }
        }
    }
    let mut shadowed_skills = Vec::new();
    if !selection.ignore_repo_skills {
        let root = cwd
            .ancestors()
            .find(|p| p.join(".git").exists())
            .unwrap_or(cwd);
        let mut ancestors = cwd
            .ancestors()
            .take_while(|p| p.starts_with(root))
            .collect::<Vec<_>>();
        ancestors.reverse();
        let dirs: &[&str] = match harness {
            "codex" => &[".agents/skills", ".codex/skills"],
            "claude" => &[".claude/skills", ".agents/skills"],
            "kimi" => &[".agents/skills", ".kimi-code/skills"],
            "grok" => &[".agents/skills", ".claude/skills", ".grok/skills"],
            _ => &[".agents/skills", ".opencode/skills", ".claude/skills"],
        };
        for ancestor in ancestors {
            for dir in dirs {
                for (name, path) in list_skills(&ancestor.join(dir))? {
                    let source = Source {
                        name: name.clone(),
                        path,
                        origin: "repository".into(),
                    };
                    if let Some(old) = selected.insert(name, source) {
                        shadowed_skills.push(old);
                    }
                }
            }
        }
    }
    let mut hooks = Vec::new();
    let mut seen = BTreeSet::new();
    if let Some(choices) = &chosen_hooks {
        for name in names(choices) {
            valid_name(&name)?;
            if !seen.insert(name.clone()) {
                continue;
            }
            let path = profiles_dir.join("hooks").join(&name).join(harness);
            if !path.is_dir() {
                bail!(
                    "hook profile {name} does not support {harness}: {}",
                    path.display()
                );
            }
            hooks.push(Source {
                name,
                path,
                origin: "profile".into(),
            });
        }
    }
    let mut instructions = Vec::new();
    let mut seen = BTreeSet::new();
    for name in names(&settings.standing_instructions)
        .into_iter()
        .chain(names(&hc.instructions))
        .chain(names(&selection.instructions))
    {
        valid_name(&name)?;
        if !seen.insert(name.clone()) {
            continue;
        }
        let path = profiles_dir.join("instructions").join(format!("{name}.md"));
        if !path.is_file() {
            bail!("instruction {name} not found: {}", path.display());
        }
        instructions.push(Source {
            name,
            path,
            origin: "profile".into(),
        });
    }
    let effective = Selection {
        skills: chosen_skills,
        hooks: chosen_hooks,
        instructions: selection.instructions.clone(),
        ignore_repo_skills: selection.ignore_repo_skills,
        target: target.clone(),
        model: model_name.clone(),
    };
    Ok(Plan {
        harness: harness.into(),
        cwd: cwd.to_path_buf(),
        settings_path,
        skills_dir,
        profiles_dir,
        base_config,
        target,
        provider,
        region,
        model_name,
        model_id,
        credentials,
        skills: selected.into_values().collect(),
        shadowed_skills,
        manage_skills,
        hooks,
        manage_hooks,
        instructions,
        selection: effective,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jsonc_preserves_strings_and_removes_comments() {
        let parsed: serde_json::Value = serde_json::from_str(
            &jsonc(
                r#"{ "url": "https://host/x,]", /* comment */ "x": [1,2,], // line
    }"#,
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(parsed["url"], "https://host/x,]");
        assert_eq!(parsed["x"], serde_json::json!([1, 2]));
    }
    #[test]
    fn relative_paths_and_missing_variables() {
        assert_eq!(
            path_value("foo bar", "command", Path::new("/tmp/config")).unwrap(),
            PathBuf::from("/tmp/config/foo bar")
        );
        let error = path_value(
            "${KITRUN_TEST_VARIABLE_THAT_DOES_NOT_EXIST}/x",
            "command",
            Path::new("/"),
        )
        .unwrap_err()
        .to_string();
        assert!(
            error.contains("command") && error.contains("KITRUN_TEST_VARIABLE_THAT_DOES_NOT_EXIST")
        );
    }
    #[test]
    fn selector_validation_and_splitting() {
        assert_eq!(names(&["a,b".into(), " c ".into()]), vec!["a", "b", "c"]);
        assert!(valid_name("../a").is_err());
    }
}
