use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Seek, SeekFrom, Write};
use std::os::unix::fs::MetadataExt;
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
    #[serde(default, skip_serializing)]
    pub title: String,
    #[serde(default)]
    pub updated: u64,
}

pub fn state_root() -> Result<PathBuf> {
    Ok(env_path("XDG_STATE_HOME")
        .unwrap_or(home()?.join(".local/state"))
        .join("kitrun"))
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
    write_json(&record_path(&record.harness, &record.id)?, record)
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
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
        serde_json::to_writer(&mut file, value)?;
        file.flush()?;
        file.sync_all()?;
        fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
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
fn claude_transcripts(
    root: &Path,
    ids: &HashSet<&str>,
    paths: &mut HashMap<String, PathBuf>,
) -> Result<()> {
    if !root.is_dir() || paths.len() == ids.len() {
        return Ok(());
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            claude_transcripts(&entry.path(), ids, paths)?;
        } else if let Some(file) = entry.file_name().to_str()
            && let Some(id) = file.strip_suffix(".jsonl")
            && ids.contains(id)
        {
            paths.entry(id.to_owned()).or_insert_with(|| entry.path());
        }
        if paths.len() == ids.len() {
            break;
        }
    }
    Ok(())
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

fn kimi_state(id: &str) -> Result<Option<(PathBuf, Value)>> {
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
        let path = workspace?.path().join(id).join("state.json");
        if !path.is_file() {
            continue;
        }
        let data: Value = serde_json::from_reader(File::open(&path)?)?;
        if data["id"] == id && data["archived"] != true {
            return Ok(Some((path, data)));
        }
    }
    Ok(None)
}

fn existing_kimi_sessions() -> Result<HashSet<String>> {
    let root = crate::config::kimi_home()?.join("sessions");
    let workspaces = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(HashSet::new()),
        Err(error) => return Err(error.into()),
    };
    let mut ids = HashSet::new();
    for workspace in workspaces {
        let workspace = workspace?;
        if workspace.path().is_dir() {
            for session in fs::read_dir(workspace.path())? {
                let session = session?;
                if let Ok(id) = session.file_name().into_string()
                    && id.starts_with("session_")
                    && session.path().join("state.json").is_file()
                {
                    ids.insert(id);
                }
            }
        }
    }
    Ok(ids)
}

type NativeSummary = (PathBuf, String, u64);

fn opencode_db() -> Result<PathBuf> {
    Ok(env_path("XDG_DATA_HOME")
        .unwrap_or(home()?.join(".local/share"))
        .join("opencode")
        .join(env_path("OPENCODE_DB").unwrap_or_else(|| "opencode.db".into())))
}

fn codex_threads(db: &Path, filter: &str) -> Result<Vec<Value>> {
    sqlite(
        db,
        &format!(
            "select id, cwd, title, updated_at as updated, rollout_path from threads where id {filter} and archived=0 and rollout_path != ''"
        ),
    )
}

fn native_sessions(harness: &str, ids: &[&str]) -> Result<HashMap<String, NativeSummary>> {
    let mut sessions = HashMap::new();
    if ids.is_empty() {
        return Ok(sessions);
    }
    match harness {
        "codex" | "opencode" => {
            let db = if harness == "codex" {
                codex_db()?
            } else {
                opencode_db()?
            };
            sessions = sqlite_sessions(harness, &db, ids)?;
        }
        "claude" => {
            let ids = ids
                .iter()
                .copied()
                .filter(|id| Uuid::parse_str(id).is_ok())
                .collect();
            let mut paths = HashMap::new();
            claude_transcripts(&claude_home()?.join("projects"), &ids, &mut paths)?;
            for (id, path) in paths {
                match claude_summary(&path) {
                    Ok(Some(summary)) => {
                        sessions.insert(id, summary);
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("Skipping native history {}: {error:#}", path.display())
                    }
                }
            }
        }
        "grok" => {
            let root = grok_home()?.join("sessions");
            for &id in ids {
                match grok_summary(&root, id) {
                    Ok(Some(summary)) => {
                        sessions.insert(id.to_owned(), summary);
                    }
                    Ok(None) => {}
                    Err(error) => eprintln!("Skipping Grok conversation {id}: {error:#}"),
                }
            }
        }
        "kimi" => {
            for &id in ids {
                let state = match kimi_state(id) {
                    Ok(state) => state,
                    Err(error) => {
                        eprintln!("Skipping Kimi conversation {id}: {error:#}");
                        continue;
                    }
                };
                if let Some((_, data)) = state
                    && let Some(cwd) = data["cwd"].as_str()
                {
                    sessions.insert(
                        id.to_owned(),
                        (
                            cwd.into(),
                            data["title"].as_str().unwrap_or("").into(),
                            data["updatedAt"].as_u64().unwrap_or(0) / 1000,
                        ),
                    );
                }
            }
        }
        _ => bail!("Unsupported harness {harness}"),
    }
    Ok(sessions)
}

fn sqlite_sessions(
    harness: &str,
    db: &Path,
    ids: &[&str],
) -> Result<HashMap<String, NativeSummary>> {
    let mut sessions = HashMap::new();
    // Keep query arguments bounded on platforms with a per-argument size limit.
    for batch in ids.chunks(256) {
        let values = batch.iter().map(|id| sql(id)).collect::<Vec<_>>().join(",");
        let rows = if harness == "codex" {
            codex_threads(db, &format!("in ({values})"))?
        } else {
            sqlite(
                db,
                &format!(
                    "select id, directory as cwd, title, time_updated / 1000 as updated from session_v2 where id in ({values}) and parent_id is null and time_archived is null"
                ),
            )?
        };
        for row in rows {
            if harness == "codex"
                && !row["rollout_path"]
                    .as_str()
                    .is_some_and(|p| Path::new(p).is_file())
            {
                continue;
            }
            if let (Some(id), Some(cwd)) = (row["id"].as_str(), row["cwd"].as_str()) {
                sessions.insert(
                    id.to_owned(),
                    (
                        cwd.into(),
                        row["title"].as_str().unwrap_or("").into(),
                        row["updated"].as_u64().unwrap_or(0),
                    ),
                );
            }
        }
    }
    Ok(sessions)
}

fn native(harness: &str, id: &str) -> Result<Option<NativeSummary>> {
    Ok(native_sessions(harness, &[id])?.remove(id))
}

/// Verify the exact native ID before returning either a saved or adoptable record.
pub fn lookup(harness: &str, cwd: &Path, id: Option<&str>) -> Result<Record> {
    lookup_with_recovery(harness, cwd, id, &HashMap::new())
}

fn lookup_with_recovery(
    harness: &str,
    cwd: &Path,
    id: Option<&str>,
    recovered: &HashMap<String, Record>,
) -> Result<Record> {
    if let Some(id) = id {
        let (native_cwd, title, updated) = native(harness, id)?
            .with_context(|| format!("No accessible {harness} conversation with ID {id}"))?;
        if let Some(record) = recovered.get(id) {
            let mut record = record.clone();
            record.title = title;
            record.updated = updated.max(record.updated);
            return Ok(record);
        }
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
    let records = managed_records(harness, &root, &dir, recovered, |ids| {
        native_sessions(harness, ids)
    })?;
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
            activity_date(r.updated),
            r.selection.target.as_deref().unwrap_or("default"),
            r.id
        );
    }
    let index = pick(io::stdin().lock(), io::stderr().lock(), records.len())?;
    Ok(records[index].clone())
}

fn activity_date(seconds: u64) -> String {
    let Ok(seconds) = libc::time_t::try_from(seconds) else {
        return "unknown".into();
    };
    let mut date = std::mem::MaybeUninit::uninit();
    // gmtime_r initializes date when it returns a non-null pointer.
    if seconds == 0 || unsafe { libc::gmtime_r(&seconds, date.as_mut_ptr()) }.is_null() {
        return "unknown".into();
    }
    let date = unsafe { date.assume_init() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02} UTC",
        i64::from(date.tm_year) + 1900,
        date.tm_mon + 1,
        date.tm_mday,
        date.tm_hour,
        date.tm_min
    )
}

fn pick(mut input: impl BufRead, mut output: impl Write, count: usize) -> Result<usize> {
    let mut line = String::new();
    loop {
        write!(output, "Select a conversation [1-{count}, q to cancel]: ")?;
        output.flush()?;
        if input.read_line(&mut line)? == 0 || matches!(line.trim(), "q" | "Q") {
            bail!("Conversation selection canceled");
        }
        if let Ok(index) = line.trim().parse::<usize>()
            && (1..=count).contains(&index)
        {
            return Ok(index - 1);
        }
        writeln!(output, "Enter a number from 1 to {count} or q to cancel.")?;
        line.clear();
    }
}

fn managed_records(
    harness: &str,
    root: &Path,
    dir: &Path,
    recovered: &HashMap<String, Record>,
    sessions: impl FnOnce(&[&str]) -> Result<HashMap<String, NativeSummary>>,
) -> Result<Vec<Record>> {
    let mut records = Vec::new();
    let mut legacy_scopes = HashMap::new();
    if dir.is_dir() {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.extension().and_then(|v| v.to_str()) != Some("json") {
                continue;
            }
            let record: Record = match File::open(&path)
                .map_err(anyhow::Error::from)
                .and_then(|file| serde_json::from_reader(file).map_err(anyhow::Error::from))
            {
                Ok(record) => record,
                Err(error) => {
                    eprintln!("Skipping history record {}: {error:#}", path.display());
                    continue;
                }
            };
            if !recovered.contains_key(&record.id) {
                records.push(record);
            }
        }
    }
    records.extend(recovered.values().cloned());
    records.retain(|record| {
        record.managed
            && record.harness == harness
            && record.scope.as_deref().or_else(|| {
                legacy_scopes
                    .entry(record.cwd.clone())
                    .or_insert_with(|| worktree(&record.cwd).ok())
                    .as_deref()
            }) == Some(root)
    });
    let ids = records
        .iter()
        .map(|record| record.id.as_str())
        .collect::<Vec<_>>();
    let eligible = sessions(&ids)?;
    records.retain_mut(|record| {
        let Some((_, title, updated)) = eligible.get(&record.id) else {
            return false;
        };
        record.title.clone_from(title);
        record.updated = record.updated.max(*updated);
        true
    });
    records.sort_by(|a, b| b.updated.cmp(&a.updated).then(a.id.cmp(&b.id)));
    Ok(records)
}

const PENDING: &str = ".kitrun-history-v1";

#[derive(Serialize, Deserialize)]
enum Pending {
    New {
        harness: String,
        id: Option<String>,
        cwd: PathBuf,
        scope: PathBuf,
        selection: Selection,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        existing_kimi_sessions: Option<HashSet<String>>,
    },
    Resume {
        record: Box<Record>,
        selection: Selection,
        evidence: TurnEvidence,
    },
}

#[derive(Serialize, Deserialize)]
struct PendingFile<T> {
    store: PathBuf,
    launch: T,
}

#[derive(Debug)]
struct AmbiguousCodex(Vec<String>);

impl std::fmt::Display for AmbiguousCodex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Multiple Codex rollout IDs in isolated launch home; use an exact ID to adopt each conversation"
        )
    }
}

impl std::error::Error for AmbiguousCodex {}

fn native_store(harness: &str) -> Result<PathBuf> {
    let path = match harness {
        "codex" => codex_db()?,
        "opencode" => opencode_db()?,
        "claude" => claude_home()?.join("projects"),
        "grok" => grok_home()?.join("sessions"),
        "kimi" => crate::config::kimi_home()?.join("sessions"),
        _ => bail!("Unsupported harness {harness}"),
    };
    Ok(std::path::absolute(path)?)
}

impl Pending {
    fn read(run: &Path) -> Result<Option<Self>> {
        let path = run.join(PENDING);
        match File::open(&path) {
            Ok(file) => {
                let entry: PendingFile<Self> = serde_json::from_reader(file)
                    .with_context(|| format!("Reading {}", path.display()))?;
                Ok((native_store(entry.launch.harness())? == entry.store).then_some(entry.launch))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn harness(&self) -> &str {
        match self {
            Self::New { harness, .. } => harness,
            Self::Resume { record, .. } => &record.harness,
        }
    }

    fn identify(&mut self, run: &Path) -> Result<Option<&str>> {
        match self {
            Self::New { id, harness, .. } => {
                if id.is_none() && harness == "codex" {
                    let mut ids = Vec::new();
                    rollout_ids(&run.join("sessions"), &mut ids)?;
                    ids.sort();
                    ids.dedup();
                    if ids.len() > 1 {
                        return Err(AmbiguousCodex(ids).into());
                    }
                    *id = ids.pop();
                }
                if id.is_none() && harness == "kimi" {
                    *id = kimi_session_id(run)?;
                }
                Ok(id.as_deref())
            }
            Self::Resume { record, .. } => Ok(Some(&record.id)),
        }
    }

    fn record(&mut self, successful_exit: bool) -> Result<Option<Record>> {
        let (harness, id) = match self {
            Self::New {
                harness,
                id: Some(id),
                ..
            } => (harness.as_str(), id.as_str()),
            Self::Resume {
                record, evidence, ..
            } => {
                if !successful_exit && !evidence.completed(record)? {
                    return Ok(None);
                }
                (record.harness.as_str(), record.id.as_str())
            }
            _ => return Ok(None),
        };
        let Some((_, title, updated)) = native(harness, id)? else {
            return Ok(None);
        };
        let record = match self {
            Self::New {
                harness,
                id,
                cwd,
                scope,
                selection,
                ..
            } => Record {
                harness: harness.clone(),
                id: id.clone().expect("identified history"),
                cwd: cwd.clone(),
                scope: Some(scope.clone()),
                selection: selection.clone(),
                managed: true,
                title,
                updated,
            },
            Self::Resume {
                record, selection, ..
            } => {
                let mut record = (**record).clone();
                record.title = title;
                record.updated = updated.max(now());
                if record.scope.is_none() {
                    record.scope = worktree(&record.cwd).ok();
                }
                record.selection = selection.clone();
                record.managed = true;
                record
            }
        };
        Ok(Some(record))
    }

    fn poll(&mut self, successful_exit: bool) -> Result<bool> {
        let Some(record) = self.record(successful_exit)? else {
            return Ok(false);
        };
        save(&record)?;
        Ok(true)
    }
}

pub struct Monitor {
    pending: Pending,
    run: PathBuf,
    _lock: Option<File>,
}

fn new_id(harness: &str) -> Result<Option<String>> {
    Ok(match harness {
        "claude" | "grok" => Some(Uuid::new_v4().to_string()),
        "opencode" => Some(format!("ses_{}", Uuid::new_v4().simple())),
        "codex" | "kimi" => None,
        _ => bail!("Unsupported harness {harness}"),
    })
}

impl Monitor {
    pub fn new(harness: &str, cwd: &Path, selection: Selection, run: &Path) -> Result<Self> {
        let id = new_id(harness)?;
        let lock = id.as_deref().map(|id| lock(harness, id)).transpose()?;
        let pending = Pending::New {
            harness: harness.into(),
            id,
            selection,
            cwd: fs::canonicalize(cwd)?,
            scope: worktree(cwd)?,
            existing_kimi_sessions: if harness == "kimi" {
                match existing_kimi_sessions() {
                    Ok(ids) => Some(ids),
                    Err(error) => {
                        eprintln!("Could not inspect existing Kimi sessions: {error:#}");
                        None
                    }
                }
            } else {
                None
            },
        };
        Ok(Self {
            pending,
            run: run.into(),
            _lock: lock,
        })
    }

    pub fn resume(record: Record, selection: Selection, lock: File, run: &Path) -> Self {
        // Older native formats can still use exit zero if their markers are unavailable.
        let evidence = TurnEvidence::capture(&record).unwrap_or_else(|error| {
            eprintln!("Could not monitor native turn completion: {error:#}");
            TurnEvidence::Unavailable
        });
        let pending = Pending::Resume {
            record: Box::new(record),
            selection,
            evidence,
        };
        Self {
            pending,
            run: run.into(),
            _lock: Some(lock),
        }
    }

    pub fn new_id(&self) -> Option<&str> {
        match &self.pending {
            Pending::New { id, .. } => id.as_deref(),
            Pending::Resume { .. } => None,
        }
    }

    pub fn stage(&self) -> Result<()> {
        write_json(
            &self.run.join(PENDING),
            &PendingFile {
                store: native_store(self.pending.harness())?,
                launch: &self.pending,
            },
        )
    }

    pub fn finish(&self) {
        if let Err(error) = fs::remove_file(self.run.join(PENDING)) {
            eprintln!("Could not clear pending session metadata: {error}");
        }
    }

    pub fn poll(&mut self, successful_exit: bool) -> Result<bool> {
        let needs_lock = self._lock.is_none();
        let harness = self.pending.harness().to_owned();
        if let Some(id) = self.pending.identify(&self.run)?
            && needs_lock
        {
            let lock = lock(&harness, id)?;
            // Keep the exact ID visible to later resumes even if the native evidence moves.
            self.stage()?;
            self._lock = Some(lock);
        }
        self.pending.poll(successful_exit)
    }
}

fn run_paths() -> Result<Vec<PathBuf>> {
    let dir = state_root()?.join("runs");
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_dir()
            && Uuid::parse_str(&entry.file_name().to_string_lossy()).is_ok()
        {
            paths.push(entry.path());
        }
    }
    Ok(paths)
}

pub fn preview_resume(harness: &str, cwd: &Path, id: Option<&str>) -> Result<Record> {
    let selected;
    let id = match id {
        Some(id) => id,
        None => {
            let recovered = preview_recoveries(harness, None)?;
            selected = lookup_with_recovery(harness, cwd, None, &recovered)?;
            &selected.id
        }
    };
    // The picker may have been open while another resume changed the selection.
    let _lock = existing_lock(harness, id)?;
    guard_resume_inner(harness, id, false)?;
    let recovered = preview_recoveries(harness, Some(id))?;
    lookup_with_recovery(harness, cwd, Some(id), &recovered)
}

fn preview_recoveries(harness: &str, locked_id: Option<&str>) -> Result<HashMap<String, Record>> {
    let mut recovered = HashMap::new();
    for run in run_paths()? {
        if has_pending(&run)
            && let Err(error) = preview_recovery(&run, harness, locked_id, &mut recovered)
        {
            eprintln!(
                "Could not read pending history in {}: {error:#}",
                run.display()
            );
        }
    }
    Ok(recovered)
}

fn preview_recovery(
    run: &Path,
    harness: &str,
    id: Option<&str>,
    recovered: &mut HashMap<String, Record>,
) -> Result<()> {
    let Some(_lease) = crate::run_files::idle_lease(run)? else {
        return Ok(());
    };
    let Some(mut pending) = Pending::read(run)? else {
        return Ok(());
    };
    if pending.harness() != harness {
        return Ok(());
    }
    let Some(pending_id) = pending.identify(run)? else {
        return Ok(());
    };
    if id.is_some_and(|id| id != pending_id) {
        return Ok(());
    }
    let _lock = if id.is_none() {
        let Ok(lock) = existing_lock(harness, pending_id) else {
            return Ok(());
        };
        lock
    } else {
        None
    };
    if let Some(record) = pending.record(false)? {
        recovered.insert(record.id.clone(), record);
    }
    Ok(())
}

pub fn recover() -> Result<()> {
    for run in run_paths()? {
        if has_pending(&run)
            && let Err(error) = recover_run(&run)
        {
            eprintln!("Could not recover history in {}: {error:#}", run.display());
        }
    }
    Ok(())
}

fn recover_run(run: &Path) -> Result<()> {
    let Some(_lease) = crate::run_files::idle_lease(run)? else {
        return Ok(());
    };
    let Some(mut pending) = Pending::read(run)? else {
        return Ok(());
    };
    let id = match pending.identify(run) {
        Ok(id) => id.map(str::to_owned),
        Err(error) if error.is::<AmbiguousCodex>() => {
            eprintln!("Could not recover history in {}: {error:#}", run.display());
            fs::remove_file(run.join(PENDING))?;
            return Ok(());
        }
        Err(error) => return Err(error),
    };
    let _lock = match id {
        Some(id) => match lock(pending.harness(), &id) {
            Ok(lock) => Some(lock),
            Err(_) => return Ok(()),
        },
        None => None,
    };
    pending.poll(false)?;
    fs::remove_file(run.join(PENDING))?;
    Ok(())
}

/// A live writer can outlast Kitrun even if it closes the inherited lock descriptor.
pub fn guard_resume(harness: &str, id: &str) -> Result<()> {
    guard_resume_inner(harness, id, true)
}

fn guard_resume_inner(harness: &str, id: &str, recover_idle: bool) -> Result<()> {
    // Read the record before inspecting pending runs. A live Kimi monitor
    // stages its exact ID before publishing history for that ID.
    let saved_kimi = harness == "kimi"
        && File::open(record_path(harness, id)?)
            .ok()
            .and_then(|file| serde_json::from_reader::<_, Record>(file).ok())
            .is_some_and(|record| record.managed && record.harness == harness && record.id == id);
    let mut codex_rollout = None;
    for run in run_paths()? {
        let Some(mut pending) = Pending::read(&run)? else {
            continue;
        };
        if pending.harness() != harness {
            continue;
        }
        let identification = pending.identify(&run);
        if identification
            .as_ref()
            .is_ok_and(|found| found.is_some_and(|found| found != id))
        {
            continue;
        }
        if let Some(_lease) = crate::run_files::idle_lease(&run)? {
            if let Err(error) = identification {
                if error.is::<AmbiguousCodex>() {
                    eprintln!("Could not recover history in {}: {error:#}", run.display());
                    if recover_idle {
                        fs::remove_file(run.join(PENDING))?;
                    }
                    continue;
                }
                if harness == "kimi" {
                    eprintln!(
                        "Could not read pending history in {}: {error:#}",
                        run.display()
                    );
                    continue;
                }
                return Err(error);
            }
            if recover_idle
                && let Some(mut pending) = Pending::read(&run)?
                && pending.identify(&run)? == Some(id)
            {
                pending.poll(false)?;
                fs::remove_file(run.join(PENDING))?;
            }
            continue;
        }
        let identified = match &identification {
            Ok(found) => found.is_some(),
            Err(error) => error
                .downcast_ref::<AmbiguousCodex>()
                .is_some_and(|ambiguous| ambiguous.0.iter().any(|candidate| candidate == id)),
        };
        if !identified && harness == "codex" {
            // A thread can reach the database before the rollout header is readable.
            let rollout = match &codex_rollout {
                Some(rollout) => rollout,
                None => codex_rollout.insert(codex_rollout_path(id)?),
            };
            if !rollout.as_ref().is_some_and(|path| {
                fs::canonicalize(&run).is_ok_and(|run| path.starts_with(run.join("sessions")))
            }) {
                continue;
            }
        }
        if !identified
            && harness == "kimi"
            && (saved_kimi
                || matches!(
                    &pending,
                    Pending::New { existing_kimi_sessions: Some(existing), .. }
                        if existing.contains(id)
                ))
        {
            continue;
        }
        bail!(
            "Cannot lock {harness} conversation {id} for resume: a native launch is still active"
        );
    }
    Ok(())
}

fn codex_rollout_path(id: &str) -> Result<Option<PathBuf>> {
    Ok(codex_threads(&codex_db()?, &format!("= {}", sql(id)))?
        .first()
        .and_then(|value| value["rollout_path"].as_str())
        .and_then(|path| fs::canonicalize(path).ok()))
}

pub fn has_pending(run: &Path) -> bool {
    !fs::symlink_metadata(run.join(PENDING))
        .is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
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

#[derive(Serialize, Deserialize)]
enum TurnEvidence {
    Journal {
        path: PathBuf,
        offset: u64,
        identity: Option<(u64, u64)>,
    },
    OpenCode {
        db: PathBuf,
        sequence: Option<u64>,
        identity: (u64, u64),
    },
    Unavailable,
}

impl TurnEvidence {
    fn capture(record: &Record) -> Result<Self> {
        let id = &record.id;
        let path = match record.harness.as_str() {
            "codex" => codex_threads(&codex_db()?, &format!("= {}", sql(id)))?
                .first()
                .and_then(|v| v["rollout_path"].as_str())
                .map(PathBuf::from),
            "claude" => {
                let mut paths = HashMap::new();
                claude_transcripts(
                    &claude_home()?.join("projects"),
                    &HashSet::from([id.as_str()]),
                    &mut paths,
                )?;
                paths.remove(id)
            }
            "grok" => grok_session_dir(&grok_home()?.join("sessions"), id)?
                .map(|path| path.join("events.jsonl")),
            "kimi" => kimi_state(id)?
                .and_then(|(path, _)| Some(path.parent()?.join("agents/main/wire.jsonl"))),
            "opencode" => {
                let db = opencode_db()?;
                let table = sqlite(
                    &db,
                    "select name from sqlite_master where type='table' and name='session_message'",
                )?;
                return if table.is_empty() {
                    Ok(Self::Unavailable)
                } else {
                    let sequence = Self::opencode_sequence(&db, id)?;
                    let metadata = fs::metadata(&db)?;
                    let identity = (metadata.dev(), metadata.ino());
                    Ok(Self::OpenCode {
                        db,
                        sequence,
                        identity,
                    })
                };
            }
            _ => None,
        };
        let Some(path) = path else {
            return Ok(Self::Unavailable);
        };
        let (offset, identity) = match fs::metadata(&path) {
            Ok(metadata) => (metadata.len(), Some((metadata.dev(), metadata.ino()))),
            Err(err) if err.kind() == io::ErrorKind::NotFound => (0, None),
            Err(err) => return Err(err).with_context(|| format!("reading {}", path.display())),
        };
        Ok(Self::Journal {
            path,
            offset,
            identity,
        })
    }

    fn opencode_sequence(db: &Path, id: &str) -> Result<Option<u64>> {
        let rows = sqlite(
            db,
            &format!(
                "select max(seq) as seq from session_message where session_id={} and type='idle' and json_extract(data,'$.outcome')='succeeded'",
                sql(id)
            ),
        )?;
        Ok(rows.first().and_then(|row| row["seq"].as_u64()))
    }

    fn completed(&mut self, record: &Record) -> Result<bool> {
        match self {
            Self::Unavailable => Ok(false),
            Self::OpenCode {
                db,
                sequence,
                identity,
            } => {
                let Ok(metadata) = fs::metadata(&*db) else {
                    return Ok(false);
                };
                Ok((metadata.dev(), metadata.ino()) == *identity
                    && Self::opencode_sequence(db, &record.id)? > *sequence)
            }
            Self::Journal {
                path,
                offset,
                identity,
            } => {
                let file = match File::open(&*path) {
                    Ok(file) => file,
                    Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
                    Err(err) => {
                        return Err(err).with_context(|| format!("reading {}", path.display()));
                    }
                };
                // A replaced or truncated journal no longer shares this launch baseline.
                let metadata = file.metadata()?;
                if metadata.len() < *offset
                    || identity.is_some_and(|identity| identity != (metadata.dev(), metadata.ino()))
                {
                    *self = Self::Unavailable;
                    return Ok(false);
                }
                let mut reader = BufReader::new(file);
                reader.seek(SeekFrom::Start(*offset))?;
                let mut line = Vec::new();
                while reader.read_until(b'\n', &mut line)? > 0 {
                    if !line.ends_with(b"\n") {
                        break;
                    }
                    if let Ok(event) = serde_json::from_slice::<Value>(&line)
                        && completed_event(&record.harness, &record.id, &event)
                    {
                        return Ok(true);
                    }
                    *offset += line.len() as u64;
                    line.clear();
                }
                Ok(false)
            }
        }
    }
}

fn completed_event(harness: &str, id: &str, event: &Value) -> bool {
    match harness {
        "codex" => event["type"] == "event_msg" && event["payload"]["type"] == "task_complete",
        "claude" => {
            event["type"] == "system"
                && event["subtype"] == "turn_duration"
                && event["sessionId"] == id
                && event["isSidechain"] == false
        }
        "grok" => event["type"] == "turn_ended" && event["outcome"] == "completed",
        "kimi" => event["type"] == "turn.ended" && event["reason"] == "completed",
        _ => false,
    }
}

fn existing_lock(harness: &str, id: &str) -> Result<Option<File>> {
    match File::open(record_path(harness, id)?.with_extension("lock")) {
        Ok(lock) => Ok(Some(try_lock(lock, harness, id)?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub fn lock(harness: &str, id: &str) -> Result<File> {
    let lock_path = record_path(harness, id)?.with_extension("lock");
    fs::create_dir_all(lock_path.parent().context("History lock has no parent")?)?;
    let mut options = fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    try_lock(options.open(&lock_path)?, harness, id)
}

fn try_lock(lock: File, harness: &str, id: &str) -> Result<File> {
    lock.try_lock()
        .with_context(|| format!("Cannot lock {} conversation {} for resume", harness, id))?;
    Ok(lock)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picker_retries_and_cancels() {
        let mut output = Vec::new();
        assert_eq!(pick(&b"bad\n0\n3\n2\n"[..], &mut output, 2).unwrap(), 1);
        assert_eq!(
            String::from_utf8(output)
                .unwrap()
                .matches("Enter a number")
                .count(),
            3
        );
        for input in [b"q\n".as_slice(), b"".as_slice()] {
            assert!(
                pick(input, io::sink(), 2)
                    .unwrap_err()
                    .to_string()
                    .contains("canceled")
            );
        }
        assert_eq!(activity_date(1_767_225_600), "2026-01-01 00:00 UTC");
        assert_eq!(activity_date(0), "unknown");
    }

    #[test]
    fn batched_sqlite_lookup_preserves_large_history_eligibility() {
        let root = std::env::temp_dir().join(format!("kitrun-test-{}", Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let db = root.join("state.sqlite");
        let rollout = root.join("rollout.jsonl");
        fs::write(&rollout, "").unwrap();
        let query = format!(
            "create table threads(id text primary key, cwd, title, updated_at, rollout_path, archived);
            with recursive ids(n) as (values(0) union all select n+1 from ids where n<1023)
            insert into threads select printf('id-%d', n), {}, printf('title-%d', n), n,
            case when n % 11 = 0 then 'missing' else {} end, n % 13 = 0 from ids;",
            sql(root.to_str().unwrap()),
            sql(rollout.to_str().unwrap())
        );
        assert!(
            Command::new("sqlite3")
                .arg(&db)
                .arg(query)
                .status()
                .unwrap()
                .success()
        );
        let ids = (0..1100).map(|n| format!("id-{n}")).collect::<Vec<_>>();
        let ids = ids.iter().map(String::as_str).collect::<Vec<_>>();
        let start = std::time::Instant::now();
        let sessions = sqlite_sessions("codex", &db, &ids).unwrap();
        eprintln!(
            "batched native lookup for {} IDs took {:?}",
            ids.len(),
            start.elapsed()
        );
        for (n, id) in ids.into_iter().enumerate() {
            if n < 1024 && n % 11 != 0 && n % 13 != 0 {
                assert_eq!(sessions[id], (root.clone(), format!("title-{n}"), n as u64));
            } else {
                assert!(!sessions.contains_key(id));
            }
        }
        fs::remove_dir_all(root).unwrap();
    }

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
        fs::write(history.join("broken.json"), b"{").unwrap();
        let root = worktree(&sub).unwrap();
        fs::remove_dir(&sub).unwrap();
        let records = managed_records("grok", &root, &history, &HashMap::new(), |ids| {
            let ids = ids.iter().copied().collect::<HashSet<_>>();
            assert_eq!(ids, HashSet::from(["older", "newer", "deleted"]));
            Ok(HashMap::from([
                ("older".into(), (repo.clone(), "older".into(), 1)),
                ("newer".into(), (repo.clone(), "newer".into(), 2)),
            ]))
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
        assert!(new_id("claude").unwrap().is_some());
        assert!(new_id("grok").unwrap().is_some());
        assert!(new_id("codex").unwrap().is_none());
        let open = new_id("opencode").unwrap().unwrap();
        assert!(Uuid::parse_str(open.strip_prefix("ses_").unwrap()).is_ok());
        assert!(new_id("other").is_err());
    }
}
