use crate::content_index::{ContentIndex, ContentKind};
use crate::model::{HARNESSES, Helper, Plan, Selection, Source};
use anyhow::{Context, Result, anyhow, bail};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Settings {
    skills_dir: Option<String>,
    profiles_dir: Option<String>,
    standing_instructions: Vec<String>,
    credential_helpers: BTreeMap<String, HelperConfig>,
    harnesses: BTreeMap<String, HarnessConfig>,
    targets: BTreeMap<String, Target>,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct HarnessConfig {
    default_target: Option<String>,
    model: Option<String>,
    skills: Option<Vec<String>>,
    hooks: Option<Vec<String>>,
    instructions: Vec<String>,
    base_config: Option<String>,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Target {
    provider: Option<String>,
    region: Option<String>,
    harnesses: BTreeMap<String, TargetHarness>,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct TargetHarness {
    default_model: Option<String>,
    models: BTreeMap<String, String>,
    env: BTreeMap<String, Binding>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    helper: String,
}
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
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
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let document = serde_json::to_string_pretty(&settings)?;
    let pending = base.join(format!(".settings-{}", uuid::Uuid::new_v4()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&pending)?;
    let publish = (|| -> Result<()> {
        writeln!(file, "{document}")?;
        file.sync_all()?;
        fs::hard_link(&pending, &path).with_context(|| format!("Creating {}", path.display()))?;
        Ok(())
    })();
    fs::remove_file(&pending)?;
    publish?;
    let mut first_installed = None;
    for harness in HARNESSES {
        let installed = env::var_os("PATH").is_some_and(|p| {
            env::split_paths(&p).any(|d| {
                d.join(harness)
                    .metadata()
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            })
        });
        if installed {
            first_installed.get_or_insert(harness);
        }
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
    if let Some(harness) = first_installed {
        println!("Preview your settings with 'kitrun {harness} --dry-run'.");
        println!(
            "Start a session with 'kitrun {harness}', or load the installers with 'kitrun {harness} -s profile:kitrun-admin'."
        );
    } else {
        println!("Install a supported harness on PATH, then run 'kitrun <harness> --dry-run'.");
    }
    Ok(())
}

fn jsonc(text: &str) -> Result<serde_json::Value> {
    let options = jsonc_parser::ParseOptions {
        allow_loose_object_property_names: false,
        ..Default::default()
    };
    jsonc_parser::parse_to_serde_value(text, &options)?.context("Empty JSONC document")
}

pub(crate) fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T> {
    let data = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    jsonc(&data)
        .and_then(|v| Ok(serde_json::from_value(v)?))
        .with_context(|| format!("parsing {}", path.display()))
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

pub(crate) fn opencode_home() -> Result<PathBuf> {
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
            let root = opencode_home()?;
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
            opencode_home()?.join("skills"),
            h.join(".claude/skills"),
            h.join(".agents/skills"),
        ],
        _ => vec![],
    })
}
fn add_skill(
    map: &mut BTreeMap<(String, PathBuf), Source>,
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
        (name.to_owned(), path.clone()),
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

fn expand_profile(
    name: &str,
    profiles: &Path,
    completed: &mut BTreeSet<String>,
    expanded: &mut Vec<String>,
    bundled: &mut bool,
) -> Result<()> {
    enum Visit {
        Profile(String),
        Skill(String),
        Done(String),
    }

    let mut pending = vec![Visit::Profile(name.to_owned())];
    let mut stack = Vec::new();
    let mut active = BTreeSet::new();
    while let Some(visit) = pending.pop() {
        let name = match visit {
            Visit::Profile(name) => name,
            Visit::Skill(selector) => {
                expanded.push(selector);
                continue;
            }
            Visit::Done(name) => {
                stack.pop();
                active.remove(&name);
                completed.insert(name);
                continue;
            }
        };
        if completed.contains(&name) {
            continue;
        }
        valid_name(&name)?;
        if !active.insert(name.clone()) {
            stack.push(name);
            bail!("skill profile cycle: {}", stack.join(" -> "));
        }
        let path = profiles.join("skills").join(format!("{name}.jsonc"));
        if name == crate::admin::PROFILE {
            if path.is_file() {
                bail!(
                    "embedded profile:{name} conflicts with configured profile {}",
                    path.display()
                );
            }
            *bundled = true;
            active.remove(&name);
            completed.insert(name);
            continue;
        }
        let members: Vec<String> = read_json(&path)
            .with_context(|| format!("reading skill profile {}", path.display()))?;
        stack.push(name.clone());
        pending.push(Visit::Done(name));
        pending.extend(names(&members).into_iter().rev().map(|member| {
            if let Some(nested) = member.strip_prefix("profile:") {
                Visit::Profile(nested.to_owned())
            } else {
                Visit::Skill(member)
            }
        }));
    }
    Ok(())
}

pub(crate) fn skill_identity(skill: &Source) -> Result<String> {
    if skill.origin == "built-in" {
        return Ok(skill.name.clone());
    }
    Ok(crate::admin::native_name(&skill.path)?.unwrap_or_else(|| skill.name.clone()))
}

fn check_skill_conflict<'a>(
    identities: &mut BTreeMap<String, &'a Source>,
    name: String,
    skill: &'a Source,
) -> Result<()> {
    if let Some(previous) = identities.insert(name.clone(), skill)
        && previous.path != skill.path
    {
        bail!(
            "conflicting skills named {name}: {} and {}",
            previous.path.display(),
            skill.path.display()
        );
    }
    Ok(())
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
    for name in settings
        .harnesses
        .keys()
        .chain(settings.targets.values().flat_map(|t| t.harnesses.keys()))
    {
        if !HARNESSES.contains(&name.as_str()) {
            bail!("unknown harness {name} in {}", settings_path.display());
        }
    }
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
        let model_name = selection
            .model
            .clone()
            .or_else(|| th.default_model.clone())
            .or_else(|| {
                if hc.default_target.as_ref() == Some(target_name) {
                    hc.model.clone()
                } else {
                    None
                }
            });
        let model_id = match &model_name { Some(name) => Some(th.models.get(name).cloned().ok_or_else(|| anyhow!("model {name} is unavailable on target {target_name} for {harness}; available models: {}", th.models.keys().cloned().collect::<Vec<_>>().join(", ")))?), None => None };
        let mut credentials = BTreeMap::new();
        for (variable, binding) in &th.env {
            if variable.is_empty() || variable.contains(['=', '\0']) {
                bail!("invalid environment variable name in target {target_name}");
            }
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
        if let Some(name) = selection.model.as_ref().or(hc.model.as_ref()) {
            bail!("a target is required to resolve model {name}");
        }
        (None, None, None, None, BTreeMap::new())
    };
    let chosen_skills = selection.skills.clone().or_else(|| hc.skills.clone());
    let manage_skills = chosen_skills.is_some() || selection.ignore_repo_skills;
    let chosen_hooks = selection.hooks.clone().or_else(|| hc.hooks.clone());
    let manage_hooks = chosen_hooks.is_some();
    let skill_selectors = chosen_skills.as_ref().map(|choices| names(choices));
    let native_roots = native_skill_roots(harness)?;
    let (grok_skills, grok_ignores) = if harness == "grok" && manage_skills {
        let config = crate::grok_skills::read_config(base_config.as_deref())?;
        let home = home()?;
        let cwd = cwd.canonicalize()?;
        let paths = crate::grok_skills::paths(
            &config,
            &cwd,
            &home,
            skill_selectors.as_ref().is_some_and(Vec::is_empty),
            selection.ignore_repo_skills,
        )?;
        let personal_roots = if skill_selectors
            .as_ref()
            .is_some_and(|choices| !choices.is_empty())
        {
            native_roots.as_slice()
        } else {
            &[]
        };
        let ignores = crate::grok_skills::ignores(&config, &cwd, &home)?;
        (
            crate::grok_skills::discover(&paths, personal_roots, &ignores)?,
            ignores,
        )
    } else {
        (vec![], vec![])
    };
    let mut selected = BTreeMap::<(String, PathBuf), Source>::new();
    let mut bundled_admin = false;
    if let Some(choices) = skill_selectors
        .as_ref()
        .filter(|choices| !choices.is_empty())
    {
        let index = ContentIndex::discover(&skills_dir, ContentKind::Skill)?;
        let mut expanded = Vec::new();
        let mut completed_profiles = BTreeSet::new();
        for selector in choices.iter().cloned() {
            let (kind, name) = if let Some(n) = selector.strip_prefix("skill:") {
                ("skill", n)
            } else if let Some(n) = selector.strip_prefix("profile:") {
                ("profile", n)
            } else {
                ("", selector.as_str())
            };
            if kind == "skill" {
                expanded.push(selector);
                continue;
            }
            valid_name(name)?;
            let profile = profiles_dir.join("skills").join(format!("{name}.jsonc"));
            let built_profile = name == crate::admin::PROFILE;
            let native = if harness == "grok" {
                grok_skills
                    .iter()
                    .any(|skill| crate::grok_skills::matches(skill, name))
            } else {
                native_roots.iter().any(|r| r.join(name).is_dir())
            };
            let personal =
                index.named(name).next().is_some() || native || crate::admin::contains(name);
            if kind.is_empty() && personal && (profile.is_file() || built_profile) {
                bail!("ambiguous {name}: use skill:{name} or profile:{name}");
            }
            if built_profile || kind == "profile" || (kind.is_empty() && profile.is_file()) {
                expand_profile(
                    name,
                    &profiles_dir,
                    &mut completed_profiles,
                    &mut expanded,
                    &mut bundled_admin,
                )?;
            } else {
                expanded.push(name.into());
            }
        }
        for selector in names(&expanded) {
            let matches = index.resolve(&selector)?;
            if !matches.is_empty() {
                for relative in matches {
                    let root = skills_dir.join(relative);
                    let name = relative.rsplit('/').next().unwrap();
                    let variant = root.join(harness);
                    let path = if variant.exists() { variant } else { root };
                    add_skill(&mut selected, name, path, "configured")?;
                }
                continue;
            }
            let name = selector
                .strip_prefix("skill:")
                .unwrap_or(&selector)
                .to_owned();
            valid_name(&name)?;
            if harness == "grok" {
                let mut matches = grok_skills
                    .iter()
                    .filter(|skill| crate::grok_skills::matches(skill, &name))
                    .peekable();
                if matches.peek().is_some() {
                    for skill in matches {
                        selected.insert((skill.name.clone(), skill.path.clone()), skill.clone());
                    }
                    continue;
                }
            } else if let Some(p) = native_roots
                .iter()
                .map(|r| r.join(&name))
                .find(|p| p.is_dir())
            {
                add_skill(&mut selected, &name, p, "native")?;
                continue;
            }
            if crate::admin::contains(&name) {
                let source = crate::admin::source(&name)?;
                selected.insert((name, source.path.clone()), source);
            } else {
                bail!(
                    "skill {name} not found in {} or native skill directories",
                    skills_dir.display()
                );
            }
        }
        if bundled_admin {
            for skill in selected.values().filter(|skill| skill.origin != "built-in") {
                crate::admin::check_skill(&skill.path)?;
            }
            for name in crate::admin::names() {
                if let Some(relative) = index.named(name).next() {
                    crate::admin::collision(name, &skills_dir.join(relative))?;
                }
                let source = crate::admin::source(name)?;
                selected.insert((name.to_owned(), source.path.clone()), source);
            }
            for root in &native_roots {
                crate::admin::check_root(root)?;
            }
        }
    } else if skill_selectors.is_none() {
        let mut directories = BTreeSet::new();
        for root in native_roots {
            for (name, path) in list_skills(&root)? {
                if crate::grok_skills::ignored(&path.join("SKILL.md"), &grok_ignores)?
                    || !directories.insert(name.clone())
                {
                    continue;
                }
                selected.insert(
                    (name.clone(), path.clone()),
                    Source {
                        name,
                        path,
                        origin: "native".into(),
                    },
                );
            }
        }
    }
    let mut shadowed_skills = Vec::new();
    if bundled_admin || !selection.ignore_repo_skills {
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
                if bundled_admin {
                    crate::admin::check_root(&ancestor.join(dir))?;
                }
                if selection.ignore_repo_skills {
                    continue;
                }
                for (name, path) in list_skills(&ancestor.join(dir))? {
                    if crate::grok_skills::ignored(&path.join("SKILL.md"), &grok_ignores)? {
                        continue;
                    }
                    let source = Source {
                        name: name.clone(),
                        path,
                        origin: "repository".into(),
                    };
                    let keys: Vec<_> = selected
                        .iter()
                        .filter(|(_, skill)| skill.name == name)
                        .map(|(key, _)| key.clone())
                        .collect();
                    for key in keys {
                        shadowed_skills.push(selected.remove(&key).unwrap());
                    }
                    selected.insert((name, source.path.clone()), source);
                }
            }
        }
    }
    let grok_defaults = grok_skills
        .into_iter()
        .filter(|skill| skill_selectors.is_none() || skill.origin == "repository")
        .collect::<Vec<_>>();
    if !grok_defaults.is_empty() {
        // A configured path may also be discovered through a standard root.
        let configured = grok_defaults
            .iter()
            .map(|skill| skill.path.join("SKILL.md").canonicalize())
            .collect::<std::io::Result<BTreeSet<_>>>()?;
        let mut duplicates = Vec::new();
        for (key, skill) in &selected {
            if matches!(skill.origin.as_str(), "native" | "repository")
                && configured.contains(&skill.path.join("SKILL.md").canonicalize()?)
            {
                duplicates.push(key.clone());
            }
        }
        for key in duplicates {
            selected.remove(&key);
        }
        for skill in grok_defaults {
            if bundled_admin {
                crate::admin::check_skill(&skill.path)?;
            }
            selected.insert((skill.name.clone(), skill.path.clone()), skill);
        }
    }
    if manage_skills {
        let identity = |skill: &Source| {
            if harness == "grok" && skill.origin != "built-in" {
                crate::grok_skills::native_name(&skill.path, &skill.name)
            } else {
                skill_identity(skill)
            }
        };
        let mut repository = BTreeMap::new();
        let mut personal = BTreeMap::new();
        let mut directories = BTreeMap::new();
        let mut shadowed = Vec::new();
        for skill in selected
            .values()
            .filter(|skill| skill.origin == "repository")
        {
            let identity = identity(skill)?;
            check_skill_conflict(&mut repository, identity, skill)?;
            check_skill_conflict(&mut directories, skill.name.clone(), skill)?;
        }
        for (key, skill) in selected
            .iter()
            .filter(|(_, skill)| skill.origin != "repository")
        {
            let identity = identity(skill)?;
            if repository.contains_key(&identity) {
                shadowed.push(key.clone());
                continue;
            }
            check_skill_conflict(&mut personal, identity, skill)?;
            check_skill_conflict(&mut directories, skill.name.clone(), skill)?;
        }
        for key in shadowed {
            shadowed_skills.push(selected.remove(&key).unwrap());
        }
    }
    let mut hooks = Vec::new();
    let mut seen = BTreeSet::new();
    if let Some(choices) = &chosen_hooks
        && !choices.is_empty()
    {
        let root = profiles_dir.join("hooks");
        let index = ContentIndex::discover(&root, ContentKind::Hook)?;
        for selector in names(choices) {
            let matches = index
                .resolve(&selector)
                .with_context(|| format!("selecting hook {selector} for {harness}"))?;
            if matches.is_empty() {
                bail!("hook profile {selector} not found for {harness}");
            }
            for name in matches {
                if !seen.insert(name.clone()) {
                    continue;
                }
                let path = root.join(name).join(harness);
                if !path.is_dir() {
                    bail!(
                        "hook profile {name} does not support {harness}: {}",
                        path.display()
                    );
                }
                hooks.push(Source {
                    name: name.clone(),
                    path,
                    origin: "profile".into(),
                });
            }
        }
    }
    let mut instructions = Vec::new();
    let mut seen = BTreeSet::new();
    let mut selectors = [
        (&settings.standing_instructions, "standing"),
        (&hc.instructions, "harness-default"),
        (&selection.instructions, "selection"),
    ]
    .into_iter()
    .flat_map(|(values, origin)| names(values).into_iter().map(move |name| (name, origin)))
    .peekable();
    if selectors.peek().is_some() {
        let root = profiles_dir.join("instructions");
        let index = ContentIndex::discover(&root, ContentKind::Instruction)?;
        for (selector, origin) in selectors {
            let matches = index.resolve(&selector)?;
            if matches.is_empty() {
                bail!("instruction {selector} not found under {}", root.display());
            }
            for name in matches {
                if seen.insert(name.clone()) {
                    instructions.push(Source {
                        name: name.clone(),
                        path: root.join(format!("{name}.md")),
                        origin: origin.into(),
                    });
                }
            }
        }
    }
    let effective = Selection {
        skills: chosen_skills,
        hooks: chosen_hooks,
        instructions: selection.instructions.clone(),
        ignore_repo_skills: selection.ignore_repo_skills,
        target: target.clone(),
        model: model_name.clone(),
    };
    let mut plan = Plan {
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
        grok_skill_ignores: Vec::new(),
        hooks,
        manage_hooks,
        instructions,
        selection: effective,
    };
    if harness == "grok" && manage_skills {
        plan.grok_skill_ignores = crate::grok_skills::scope_ignores(&plan, &home()?)?;
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jsonc_preserves_strings_and_removes_comments() {
        let parsed = jsonc(
            r#"{ "url": "https://host/x,]", /* comment */ "x": [1,2,], // line
    }"#,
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
