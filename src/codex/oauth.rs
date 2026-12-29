use serde_json::{Map, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::Path,
};

const STORE: &str = ".credentials.json";
const BASELINE: &str = ".kitrun-mcp-oauth-baseline";
const NATIVE_HOME: &str = ".kitrun-mcp-oauth-home";

type Rows = Map<String, Value>;

fn store_lock(home: &Path) -> io::Result<File> {
    // Use the same aggregate-store lock as Codex 0.180.0, including for a
    // direct Codex launch using the native home.
    let directory = home.join("mcp-oauth-locks");
    fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&directory)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(directory.join("file-store.lock"))?;
    file.lock()?;
    Ok(file)
}

fn read_store(path: &Path) -> io::Result<Option<Rows>> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidData, "Invalid MCP OAuth store JSON")
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

pub(super) fn stage(native: &Path, run: &Path) -> io::Result<()> {
    let _lock = store_lock(native)?;
    let original = read_store(&native.join(STORE))?;
    if let Some(rows) = original.as_ref() {
        write_private(&run.join(STORE), &serde_json::to_vec(rows)?)?;
    }
    write_private(
        &run.join(BASELINE),
        &serde_json::to_vec(&original.unwrap_or_default())?,
    )?;
    write_private(
        &run.join(NATIVE_HOME),
        native.as_os_str().as_encoded_bytes(),
    )
}

pub(crate) fn reconcile(run: &Path) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;

    let native = match fs::read(run.join(NATIVE_HOME)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let native = Path::new(std::ffi::OsStr::from_bytes(&native));
    let baseline = read_store(&run.join(BASELINE))?
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Missing MCP OAuth baseline"))?;
    let session = read_store(&run.join(STORE))?.unwrap_or_default();
    if baseline == session {
        return fs::remove_file(run.join(NATIVE_HOME));
    }

    let _lock = store_lock(native)?;
    let path = native.join(STORE);
    let current = read_store(&path)?.unwrap_or_default();
    let mut merged = current.clone();
    let mut conflicts = 0;
    for key in baseline
        .keys()
        .chain(session.keys().filter(|key| !baseline.contains_key(*key)))
    {
        let before = baseline.get(key);
        let after = session.get(key);
        if before == after || current.get(key) == after {
            continue;
        }
        if current.get(key) != before {
            conflicts += 1;
            continue;
        }
        if let Some(row) = after {
            merged.insert(key.clone(), row.clone());
        } else {
            merged.remove(key);
        }
    }

    if merged != current {
        // Apply changes only to a destination native Codex would also write.
        // This check also prevents replacing a symlink or an unwritable file.
        let file = OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path);
        match file {
            Ok(file) if !file.metadata()?.is_file() => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "MCP OAuth store must be a regular file",
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        if merged.is_empty() {
            fs::remove_file(path)?;
        } else {
            let temporary = native.join(format!(".kitrun-mcp-oauth-{}", uuid::Uuid::new_v4()));
            let result = write_private(&temporary, &serde_json::to_vec(&merged)?)
                .and_then(|()| fs::rename(&temporary, path));
            if result.is_err() {
                let _ = fs::remove_file(temporary);
            }
            result?;
        }
    }
    if conflicts != 0 {
        eprintln!(
            "Kitrun kept {conflicts} MCP OAuth credential update(s) already in the native store after concurrent changes."
        );
    }
    // Cleanup can now remove the staged store and baseline in any order.
    fs::remove_file(run.join(NATIVE_HOME))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_cleanup_does_not_reconcile_removed_staging_files() {
        let root = std::env::temp_dir().join(format!("kitrun-oauth-{}", uuid::Uuid::new_v4()));
        let native = root.join("native");
        let run = root.join("run");
        fs::create_dir_all(&native).unwrap();
        fs::create_dir(&run).unwrap();
        fs::write(native.join(STORE), r#"{"unchanged":1,"changed":1}"#).unwrap();
        stage(&native, &run).unwrap();
        let credentials = r#"{"changed":2,"unchanged":1}"#;
        fs::write(run.join(STORE), credentials).unwrap();

        reconcile(&run).unwrap();
        // Simulate cleanup interrupted after deleting the session store.
        fs::remove_file(run.join(STORE)).unwrap();
        reconcile(&run).unwrap();

        assert_eq!(fs::read_to_string(native.join(STORE)).unwrap(), credentials);
        assert!(!run.join(NATIVE_HOME).exists());
        fs::remove_dir_all(root).unwrap();
    }
}
