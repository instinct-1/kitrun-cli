use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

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
    pub selection: Selection,
    #[serde(default)]
    pub managed: bool,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub updated: u64,
}

fn home() -> Result<PathBuf> {
    Ok(PathBuf::from(
        std::env::var_os("HOME").context("HOME is not set")?,
    ))
}
pub fn state_root() -> Result<PathBuf> {
    Ok(std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or(home()?.join(".local/state"))
        .join("kitrun"))
}
pub fn run_dir() -> Result<PathBuf> {
    let path = state_root()?.join("runs").join(Uuid::new_v4().to_string());
    fs::create_dir_all(&path)?;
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
    if let Ok(o) = output {
        if o.status.success() {
            let s = String::from_utf8(o.stdout)?;
            return Ok(fs::canonicalize(s.trim_end())?);
        }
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
fn find_jsonl(root: &Path, id: &str) -> Result<Option<PathBuf>> {
    if !root.is_dir() {
        return Ok(None);
    }
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        if path.is_dir() {
            if let Some(p) = find_jsonl(&path, id)? {
                return Ok(Some(p));
            }
        } else if path.file_name().and_then(|v| v.to_str()) == Some(&format!("{id}.jsonl")) {
            return Ok(Some(path));
        }
    }
    Ok(None)
}
fn native(harness: &str, id: &str) -> Result<Option<(PathBuf, String, u64)>> {
    let home = home()?;
    let rows = match harness {
        "codex" => {
            let root = std::env::var_os("CODEX_SQLITE_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("CODEX_HOME").map(PathBuf::from))
                .unwrap_or(home.join(".codex"));
            sqlite(
                &root.join("state_5.sqlite"),
                &format!(
                    "select cwd, title, updated_at as updated, rollout_path from threads where id={} and archived=0 and rollout_path != ''",
                    sql(id)
                ),
            )?
        }
        "grok" => sqlite(
            &home.join(".grok/sessions/session_search.sqlite"),
            &format!(
                "select cwd, title, updated_at as updated from session_docs where session_id={}",
                sql(id)
            ),
        )?,
        "opencode" => {
            let root = std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or(home.join(".local/share"));
            sqlite(
                &root.join("opencode/opencode.db"),
                &format!(
                    "select directory as cwd, title, time_updated / 1000 as updated from session_v2 where id={} and parent_id is null and time_archived is null",
                    sql(id)
                ),
            )?
        }
        "kimi" => {
            let output = Command::new("kimi")
                .args(["session", "list", "--all", "--json"])
                .output()
                .context("Cannot inspect Kimi sessions")?;
            if !output.status.success() {
                bail!(
                    "Kimi session list failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                );
            }
            let items: Vec<Value> = serde_json::from_slice(&output.stdout)?;
            return Ok(items
                .into_iter()
                .find(|v| v["id"].as_str() == Some(id))
                .and_then(|v| {
                    Some((
                        PathBuf::from(v["workDir"].as_str()?),
                        v["metadata"]["title"].as_str().unwrap_or("").to_string(),
                        v["updatedAt"].as_u64().unwrap_or(0) / 1000,
                    ))
                }));
        }
        "claude" => {
            if Uuid::parse_str(id).is_err() {
                return Ok(None);
            }
            if let Some(path) = find_jsonl(&home.join(".claude/projects"), id)? {
                let file = File::open(path)?;
                for line in BufReader::new(file).lines().take(64) {
                    let v: Value = match serde_json::from_str(&line?) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    if let Some(cwd) = v["cwd"].as_str() {
                        return Ok(Some((cwd.into(), String::new(), 0)));
                    }
                }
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
            record.updated = updated;
            return Ok(record);
        }
        return Ok(Record {
            harness: harness.into(),
            id: id.into(),
            cwd: native_cwd,
            selection: Selection::default(),
            managed: false,
            title,
            updated,
        });
    }
    let root = worktree(cwd)?;
    let dir = state_root()?.join("history").join(key(harness));
    let mut records = Vec::new();
    if dir.is_dir() {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.extension().and_then(|v| v.to_str()) != Some("json") {
                continue;
            }
            let record: Record = serde_json::from_reader(File::open(path)?)?;
            if record.harness != harness || worktree(&record.cwd).ok().as_ref() != Some(&root) {
                continue;
            }
            if let Some((_, title, updated)) = native(harness, &record.id)? {
                records.push(Record {
                    title,
                    updated,
                    ..record
                });
            }
        }
    }
    records.sort_by(|a, b| b.updated.cmp(&a.updated).then(a.id.cmp(&b.id)));
    if records.is_empty() {
        bail!("No managed {harness} conversations for {}", root.display());
    }
    eprintln!("Managed {harness} conversations:");
    for (i, r) in records.iter().enumerate() {
        eprintln!(
            "{}: {} | {} | {} | {}",
            i + 1,
            r.title,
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

/// An ID can be preassigned to Claude and Grok; Codex is identified by its isolated rollout directory.
pub struct Monitor {
    pub id: Option<String>,
    harness: String,
    selection: Selection,
    run: PathBuf,
    saved: bool,
}
pub fn begin(harness: &str, _cwd: &Path, selection: Selection, run: &Path) -> Result<Monitor> {
    let id = match harness {
        "claude" | "grok" => Some(Uuid::new_v4().to_string()),
        "codex" | "kimi" | "opencode" => None,
        _ => bail!("Unsupported harness {harness}"),
    };
    Ok(Monitor {
        id,
        harness: harness.into(),
        selection,
        run: run.into(),
        saved: false,
    })
}
fn rollout_ids(root: &Path, ids: &mut Vec<String>) -> Result<()> {
    if !root.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        if path.is_dir() {
            rollout_ids(&path, ids)?;
        } else if let Some(name) = path
            .file_name()
            .and_then(|x| x.to_str())
            .and_then(|x| x.strip_suffix(".jsonl"))
        {
            if name.len() >= 36 {
                if let Some(id) = name.get(name.len() - 36..) {
                    if Uuid::parse_str(id).is_ok() {
                        ids.push(id.to_string());
                    }
                }
            }
        }
    }
    Ok(())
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
        if let Some(id) = &self.id {
            if let Some((cwd, title, updated)) = native(&self.harness, id)? {
                save(&Record {
                    harness: self.harness.clone(),
                    id: id.clone(),
                    cwd,
                    selection: self.selection.clone(),
                    managed: true,
                    title,
                    updated,
                })?;
                self.saved = true;
            }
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
            "",
        )
        .unwrap();
        fs::write(dir.join("bad.jsonl"), "").unwrap();
        let mut ids = vec![];
        rollout_ids(&dir, &mut ids).unwrap();
        assert_eq!(ids, vec![id]);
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
        assert!(begin("other", dir, Selection::default(), dir).is_err());
    }
}
