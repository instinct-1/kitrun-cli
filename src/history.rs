use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::{claude_home, env_path, grok_home, home};
use crate::model::Selection;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record {
    pub harness: String,
    pub id: String,
    pub cwd: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scope: Option<PathBuf>,
    pub selection: Selection,
    #[serde(default)]
    pub managed: bool,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub updated: u64,
}

pub fn state_root() -> Result<PathBuf> {
    Ok(env_path("XDG_STATE_HOME")
        .unwrap_or(home()?.join(".local/state"))
        .join("kitrun"))
}
pub fn run_dir() -> Result<PathBuf> {
    let runs = state_root()?.join("runs");
    fs::create_dir_all(&runs)?;
    let path = runs.join(Uuid::new_v4().to_string());
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&path)?;
    Ok(path)
}
fn key(s: &str) -> String {
    s.as_bytes().iter().map(|x| format!("{x:02x}")).collect()
}
fn record_path(harness: &str, id: &str) -> Result<PathBuf> {
    Ok(state_root()?
        .join("history")
        .join(key(harness))
        .join(format!("{}.json", key(id))))
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
/// Record only after a new session exists, or after an adopted resume succeeds.
pub fn save(record: &Record) -> Result<()> {
    let path = record_path(&record.harness, &record.id)?;
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".{}.tmp", Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        serde_json::to_writer(&mut file, record)?;
        file.flush()?;
        file.sync_all()?;
        fs::rename(&tmp, &path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
pub fn mark_success(mut record: Record, selection: Selection) -> Result<()> {
    if record.scope.is_none() {
        record.scope = worktree(&record.cwd).ok();
    }
    record.selection = selection;
    record.managed = true;
    record.updated = now();
    save(&record)
}
pub fn worktree(cwd: &Path) -> Result<PathBuf> {
    let cwd = fs::canonicalize(cwd).with_context(|| format!("Cannot access {}", cwd.display()))?;
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(&cwd)
        .output();
    if let Ok(o) = output
        && o.status.success()
    {
        let s = String::from_utf8(o.stdout)?;
        return Ok(fs::canonicalize(s.strip_suffix('\n').unwrap_or(&s))?);
    }
    Ok(cwd)
}
fn sqlite(path: &Path, query: &str) -> Result<Vec<Value>> {
    if !path.is_file() {
        return Ok(vec![]);
    }
    let output = Command::new("sqlite3")
        .arg("-readonly")
        .arg("-json")
        .args(["-cmd", ".timeout 1000"])
        .arg(path)
        .arg(query)
        .output()
        .context("sqlite3 is required to inspect native session metadata")?;
    if !output.status.success() {
        bail!(
            "Cannot inspect native history {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    if output.stdout.is_empty() {
        return Ok(vec![]);
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}
fn sql(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn codex_db() -> Result<PathBuf> {
    Ok(env_path("CODEX_SQLITE_HOME")
        .or_else(|| env_path("CODEX_HOME"))
        .unwrap_or(home()?.join(".codex"))
        .join("state_5.sqlite"))
}

pub fn check_codex_provider(id: &str, target: &str, provider: &str) -> Result<()> {
    let rows = sqlite(
        &codex_db()?,
        &format!("select model_provider from threads where id={}", sql(id)),
    )?;
    if let Some(saved) = rows.first().and_then(|v| v["model_provider"].as_str())
        && saved != provider
    {
        bail!(
            "Codex cannot resume thread {id} on target {target}: its native provider is {saved}, but the selected target uses {provider}. Start a new session for this provider."
        );
    }
    Ok(())
}
fn find_jsonl(root: &Path, id: &str) -> Result<Option<PathBuf>> {
    if !root.is_dir() {
        return Ok(None);
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            if let Some(p) = find_jsonl(&path, id)? {
                return Ok(Some(p));
            }
        } else if path.file_name().and_then(|v| v.to_str()) == Some(&format!("{id}.jsonl")) {
            return Ok(Some(path));
        }
    }
    Ok(None)
}
fn modified_at(file: &File) -> Result<u64> {
    Ok(file
        .metadata()?
        .modified()?
        .duration_since(UNIX_EPOCH)?
        .as_secs())
}

pub(crate) fn grok_session_dir(sessions: &Path, id: &str) -> Result<Option<PathBuf>> {
    if Uuid::parse_str(id).is_err() {
        return Ok(None);
    }
    let folders = match fs::read_dir(sessions) {
        Ok(folders) => folders,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    for folder in folders {
        let folder = folder?;
        if !folder.file_type()?.is_dir() {
            continue;
        }
        let session = folder.path().join(id);
        if session.join("summary.json").is_file() {
            return Ok(Some(session));
        }
    }
    Ok(None)
}

fn grok_summary(root: &Path, id: &str) -> Result<Option<(PathBuf, String, u64)>> {
    if Uuid::parse_str(id).is_err() || !root.is_dir() {
        return Ok(None);
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path().join(id).join("summary.json");
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
            Err(err) => return Err(err).with_context(|| format!("reading {}", path.display())),
        };
        let updated = modified_at(&file)?;
        let summary: Value = serde_json::from_reader(file)?;
        if summary["info"]["id"].as_str() == Some(id)
            && let Some(cwd) = summary["info"]["cwd"].as_str()
        {
            let title = summary["generated_title"]
                .as_str()
                .unwrap_or("")
                .to_string();
            return Ok(Some((cwd.into(), title, updated)));
        }
    }
    Ok(None)
}

fn claude_summary(path: &Path) -> Result<Option<(PathBuf, String, u64)>> {
    let file = File::open(path)?;
    let updated = modified_at(&file)?;
    let mut cwd = None;
    let mut title = String::new();
    let mut custom_title = None;
    for line in BufReader::new(file).lines() {
        let Ok(v) = serde_json::from_str::<Value>(&line?) else {
            continue;
        };
        if cwd.is_none() {
            cwd = v["cwd"].as_str().map(PathBuf::from);
        }
        if let Some(value) = v["customTitle"].as_str() {
            custom_title = Some(value.to_owned());
        }
        if let Some(value) = v["summary"].as_str().or_else(|| v["aiTitle"].as_str()) {
            title = value.to_owned();
        } else if title.is_empty() && v["type"] == "user" {
            let content = &v["message"]["content"];
            if let Some(value) = content.as_str().or_else(|| {
                content
                    .as_array()?
                    .iter()
                    .find_map(|item| item["text"].as_str())
            }) {
                title = value.to_owned();
            }
        }
    }
    Ok(cwd.map(|cwd| (cwd, custom_title.unwrap_or(title), updated)))
}

fn kimi_summary(id: &str) -> Result<Option<(PathBuf, String, u64)>> {
    if !id.starts_with("session_")
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return Ok(None);
    }
    let root = crate::config::kimi_home()?.join("sessions");
    if !root.is_dir() {
        return Ok(None);
    }
    for workspace in fs::read_dir(root)? {
        let workspace = workspace?;
        let path = workspace.path().join(id).join("state.json");
        if !path.is_file() {
            continue;
        }
        let data: Value = serde_json::from_reader(File::open(path)?)?;
        if data["id"] == id
            && data["archived"] != true
            && let Some(cwd) = data["cwd"].as_str()
        {
            return Ok(Some((
                cwd.into(),
                data["title"].as_str().unwrap_or("").into(),
                data["updatedAt"].as_u64().unwrap_or(0) / 1000,
            )));
        }
    }
    Ok(None)
}

fn native(harness: &str, id: &str) -> Result<Option<(PathBuf, String, u64)>> {
    let home = home()?;
    let rows = match harness {
        "codex" => sqlite(
            &codex_db()?,
            &format!(
                "select cwd, title, updated_at as updated, rollout_path from threads where id={} and archived=0 and rollout_path != ''",
                sql(id)
            ),
        )?,
        "grok" => return grok_summary(&grok_home()?.join("sessions"), id),
        "opencode" => {
            let root = env_path("XDG_DATA_HOME")
                .unwrap_or(home.join(".local/share"))
                .join("opencode");
            let db = root.join(env_path("OPENCODE_DB").unwrap_or_else(|| "opencode.db".into()));
            sqlite(
                &db,
                &format!(
                    "select directory as cwd, title, time_updated / 1000 as updated from session_v2 where id={} and parent_id is null and time_archived is null",
                    sql(id)
                ),
            )?
        }
        "kimi" => return kimi_summary(id),
        "claude" => {
            if Uuid::parse_str(id).is_err() {
                return Ok(None);
            }
            if let Some(path) = find_jsonl(&claude_home()?.join("projects"), id)? {
                return claude_summary(&path);
            }
            return Ok(None);
        }
        _ => bail!("Unsupported harness {harness}"),
    };
    if harness == "codex"
        && rows
            .first()
            .and_then(|v| v["rollout_path"].as_str())
            .is_some_and(|p| !Path::new(p).is_file())
    {
        return Ok(None);
    }
    Ok(rows.first().and_then(|v| {
        Some((
            PathBuf::from(v["cwd"].as_str()?),
            v["title"].as_str().unwrap_or("").to_string(),
            v["updated"].as_u64().unwrap_or(0),
        ))
    }))
}
/// Verify the exact native ID before returning either a saved or adoptable record.
pub fn lookup(harness: &str, cwd: &Path, id: Option<&str>) -> Result<Record> {
    if let Some(id) = id {
        let (native_cwd, title, updated) = native(harness, id)?
            .with_context(|| format!("No accessible {harness} conversation with ID {id}"))?;
        let path = record_path(harness, id)?;
        if path.is_file() {
            let mut record: Record = serde_json::from_reader(File::open(path)?)?;
            if record.harness != harness || record.id != id {
                bail!("Invalid managed history record");
            }
            record.title = title;
            record.updated = updated.max(record.updated);
            return Ok(record);
        }
        return Ok(Record {
            harness: harness.into(),
            id: id.into(),
            scope: worktree(&native_cwd).ok(),
            cwd: native_cwd,
            selection: Selection::default(),
            managed: false,
            title,
            updated,
        });
    }
    let root = worktree(cwd)?;
    let dir = state_root()?.join("history").join(key(harness));
    let records = managed_records(harness, &root, &dir, |id| native(harness, id))?;
    if records.is_empty() {
        bail!("No managed {harness} conversations for {}", root.display());
    }
    eprintln!("Managed {harness} conversations");
    for (i, r) in records.iter().enumerate() {
        eprintln!(
            "{}. {} | {} | {} | {}",
            i + 1,
            r.title
                .chars()
                .filter(|c| !c.is_control())
                .take(120)
                .collect::<String>(),
            r.updated,
            r.selection.target.as_deref().unwrap_or("default"),
            r.id
        );
    }
    eprint!("Select a conversation [1-{}]: ", records.len());
    io::stderr().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let index: usize = input.trim().parse().context("Invalid selection")?;
    records
        .get(index.wrapping_sub(1))
        .cloned()
        .context("Invalid selection")
}

fn record_scope(record: &Record) -> Option<PathBuf> {
    record.scope.clone().or_else(|| worktree(&record.cwd).ok())
}

fn managed_records(
    harness: &str,
    root: &Path,
    dir: &Path,
    mut session: impl FnMut(&str) -> Result<Option<(PathBuf, String, u64)>>,
) -> Result<Vec<Record>> {
    let mut records = Vec::new();
    if dir.is_dir() {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.extension().and_then(|v| v.to_str()) != Some("json") {
                continue;
            }
            let record: Record = serde_json::from_reader(File::open(path)?)?;
            if !record.managed
                || record.harness != harness
                || record_scope(&record).as_deref() != Some(root)
            {
                continue;
            }
            if let Some((_, title, updated)) = session(&record.id)? {
                records.push(Record {
                    title,
                    updated: updated.max(record.updated),
                    ..record
                });
            }
        }
    }
    records.sort_by(|a, b| b.updated.cmp(&a.updated).then(a.id.cmp(&b.id)));
    Ok(records)
}

/// New native identities come from launch-specific inputs or outputs.
pub struct Monitor {
    pub id: Option<String>,
    harness: String,
    selection: Selection,
    run: PathBuf,
    cwd: PathBuf,
    scope: PathBuf,
    saved: bool,
}
pub fn begin(harness: &str, cwd: &Path, selection: Selection, run: &Path) -> Result<Monitor> {
    let id = match harness {
        "claude" | "grok" => Some(Uuid::new_v4().to_string()),
        "opencode" => Some(format!("ses_{}", Uuid::new_v4().simple())),
        "codex" | "kimi" => None,
        _ => bail!("Unsupported harness {harness}"),
    };
    Ok(Monitor {
        id,
        harness: harness.into(),
        selection,
        run: run.into(),
        cwd: fs::canonicalize(cwd)?,
        scope: worktree(cwd)?,
        saved: false,
    })
}
fn rollout_ids(root: &Path, ids: &mut Vec<String>) -> Result<()> {
    if !root.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            rollout_ids(&entry.path(), ids)?;
            continue;
        }
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(|name| {
            let name = name.strip_prefix("rollout-")?.strip_suffix(".jsonl")?;
            name.get(name.len().checked_sub(36)?..)
        }) else {
            continue;
        };
        if Uuid::parse_str(id).is_err() {
            continue;
        }
        let mut reader = BufReader::new(File::open(entry.path())?);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let Ok(meta) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if meta["type"] == "session_meta"
            && meta["payload"]["id"].as_str() == Some(id)
            && meta["payload"]["source"].get("subagent").is_none()
        {
            ids.push(id.into());
        }
    }
    Ok(())
}

fn kimi_session_id(run: &Path) -> Result<Option<String>> {
    let path = run.join("kimi-session.json");
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err).with_context(|| format!("reading {}", path.display())),
    };
    let hook: Value =
        serde_json::from_reader(file).with_context(|| format!("reading {}", path.display()))?;
    let id = hook["session_id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .context("Kimi SessionStart payload is missing session_id")?;
    Ok(Some(id.to_owned()))
}

impl Monitor {
    /// Call periodically while the child runs, and once after it exits. Never infer identity from a shared store.
    pub fn poll(&mut self) -> Result<bool> {
        if self.saved {
            return Ok(true);
        }
        if self.id.is_none() && self.harness == "codex" {
            let mut ids = Vec::new();
            rollout_ids(&self.run.join("sessions"), &mut ids)?;
            ids.sort();
            ids.dedup();
            if ids.len() == 1 {
                self.id = ids.pop();
            } else if ids.len() > 1 {
                bail!("Multiple Codex rollout IDs in isolated launch home");
            }
        }
        if self.id.is_none() && self.harness == "kimi" {
            self.id = kimi_session_id(&self.run)?;
        }
        if let Some(id) = &self.id
            && let Some((_, title, updated)) = native(&self.harness, id)?
        {
            save(&Record {
                harness: self.harness.clone(),
                id: id.clone(),
                cwd: self.cwd.clone(),
                scope: Some(self.scope.clone()),
                selection: self.selection.clone(),
                managed: true,
                title,
                updated,
            })?;
            self.saved = true;
        }
        Ok(self.saved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_and_sql_are_safe() {
        assert_ne!(key("../x"), key("x"));
        assert_eq!(sql("x' OR 1=1 --"), "'x'' OR 1=1 --'");
    }
    #[test]
    fn isolated_rollouts_find_only_valid_ids() {
        let dir = std::env::temp_dir().join(format!("kitrun-test-{}", Uuid::new_v4()));
        fs::create_dir_all(dir.join("2026/01/01")).unwrap();
        let id = Uuid::new_v4().to_string();
        fs::write(
            dir.join("2026/01/01")
                .join(format!("rollout-2026-01-01T00-00-00-{id}.jsonl")),
            serde_json::json!({"type": "session_meta", "payload": {"id": id}}).to_string(),
        )
        .unwrap();
        fs::write(dir.join("bad.jsonl"), "").unwrap();
        let mut ids = vec![];
        rollout_ids(&dir, &mut ids).unwrap();
        assert_eq!(ids, vec![id]);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn kimi_hooks_identify_only_their_own_run() {
        let dir = std::env::temp_dir().join(format!("kitrun-test-{}", Uuid::new_v4()));
        let first = dir.join("first");
        let second = dir.join("second");
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        assert_eq!(kimi_session_id(&first).unwrap(), None);
        fs::write(
            first.join("kimi-session.json"),
            r#"{"session_id":"ses_first"}"#,
        )
        .unwrap();
        fs::write(
            second.join("kimi-session.json"),
            r#"{"session_id":"ses_second"}"#,
        )
        .unwrap();
        assert_eq!(
            kimi_session_id(&first).unwrap().as_deref(),
            Some("ses_first")
        );
        assert_eq!(
            kimi_session_id(&second).unwrap().as_deref(),
            Some("ses_second")
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn picker_filters_linked_worktrees_and_stale_records() {
        let dir = std::env::temp_dir().join(format!("kitrun-test-{}", Uuid::new_v4()));
        let repo = dir.join("repo");
        let sub = repo.join("sub");
        let other = dir.join("linked");
        let history = dir.join("history");
        fs::create_dir_all(&sub).unwrap();
        fs::create_dir(&history).unwrap();
        for args in [
            vec!["init", "-q"],
            vec![
                "-c",
                "user.name=Kitrun",
                "-c",
                "user.email=kitrun@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--allow-empty",
                "-qm",
                "fixture",
            ],
            vec!["worktree", "add", "--detach", "-q", other.to_str().unwrap()],
        ] {
            assert!(
                Command::new("git")
                    .args(args)
                    .current_dir(&repo)
                    .status()
                    .unwrap()
                    .success()
            );
        }
        for (id, cwd, managed) in [
            ("older", &repo, true),
            ("newer", &sub, true),
            ("deleted", &repo, true),
            ("unmanaged", &repo, false),
            ("other", &other, true),
        ] {
            let record = Record {
                harness: "grok".into(),
                id: id.into(),
                cwd: cwd.clone(),
                scope: if id == "newer" {
                    Some(worktree(cwd).unwrap())
                } else {
                    None
                },
                selection: Selection::default(),
                managed,
                title: String::new(),
                updated: 0,
            };
            fs::write(
                history.join(format!("{id}.json")),
                serde_json::to_vec(&record).unwrap(),
            )
            .unwrap();
        }
        let root = worktree(&sub).unwrap();
        fs::remove_dir(&sub).unwrap();
        let records = managed_records("grok", &root, &history, |id| {
            let updated = match id {
                "older" => 1,
                "newer" => 2,
                "deleted" => return Ok(None),
                _ => panic!("unrelated ID queried: {id}"),
            };
            Ok(Some((repo.clone(), id.into(), updated)))
        })
        .unwrap();
        assert_eq!(
            records.into_iter().map(|r| r.id).collect::<Vec<_>>(),
            ["newer", "older"]
        );
        assert_ne!(root, worktree(&other).unwrap());
        assert_eq!(worktree(&dir).unwrap(), fs::canonicalize(&dir).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_supported_harnesses_get_preassigned_ids() {
        let dir = Path::new("/tmp");
        assert!(
            begin("claude", dir, Selection::default(), dir)
                .unwrap()
                .id
                .is_some()
        );
        assert!(
            begin("grok", dir, Selection::default(), dir)
                .unwrap()
                .id
                .is_some()
        );
        assert!(
            begin("codex", dir, Selection::default(), dir)
                .unwrap()
                .id
                .is_none()
        );
        let open = begin("opencode", dir, Selection::default(), dir)
            .unwrap()
            .id
            .unwrap();
        assert!(Uuid::parse_str(open.strip_prefix("ses_").unwrap()).is_ok());
        assert!(begin("other", dir, Selection::default(), dir).is_err());
    }
}
