use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};
use uuid::Uuid;

const OWNER: &str = ".kitrun-owner-v1";
const CHILD: &str = ".kitrun-child-v1";
const EXTERNAL_LEADER: &str = ".kitrun-external-leader";

pub struct RunFiles {
    path: PathBuf,
    lease: Option<File>,
}

impl RunFiles {
    pub fn create(harness: &str) -> Result<Self> {
        let runs = crate::history::state_root()?.join("runs");
        fs::create_dir_all(&runs)?;
        for entry in fs::read_dir(&runs)?.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir())
                && Uuid::parse_str(&entry.file_name().to_string_lossy()).is_ok()
            {
                clean_if_idle(&path);
            }
        }
        let path = runs.join(Uuid::new_v4().to_string());
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        let setup = (|| -> Result<File> {
            let lease = File::open(&path)?;
            lease.try_lock()?;
            fs::write(path.join(OWNER), harness)?;
            Ok(lease)
        })();
        match setup {
            Ok(lease) => Ok(Self {
                path,
                lease: Some(lease),
            }),
            Err(error) => {
                let _ = fs::remove_dir_all(path);
                Err(error)
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn attach(&self, command: &mut Command, unmanaged_grok_leader: bool) -> Result<()> {
        let pid_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.path.join(CHILD))?;
        if unmanaged_grok_leader {
            File::create(self.path.join(EXTERNAL_LEADER))?;
        }
        let lease = self
            .lease
            .as_ref()
            .context("Run lease is missing")?
            .as_raw_fd();
        // The child inherits the locked open file description. Only the child's
        // copy crosses exec, so other commands launched by Kitrun do not retain it.
        // Register the native PID before exec in case the program closes descriptors.
        unsafe {
            command.pre_exec(move || {
                if libc::fcntl(lease, libc::F_SETFD, 0) == -1 {
                    return Err(io::Error::last_os_error());
                }
                let pid = libc::getpid().to_ne_bytes();
                if libc::write(pid_file.as_raw_fd(), pid.as_ptr().cast(), pid.len())
                    != pid.len() as isize
                {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        Ok(())
    }

    pub fn spawn_failed(&self) {
        self.remove_marker(EXTERNAL_LEADER);
        self.child_exited();
    }

    pub fn child_exited(&self) {
        self.remove_marker(CHILD);
    }

    fn remove_marker(&self, name: &str) {
        if let Err(error) = fs::remove_file(self.path.join(name))
            && error.kind() != io::ErrorKind::NotFound
        {
            eprintln!("Kitrun could not remove {name}: {error}");
        }
    }
}

impl Drop for RunFiles {
    fn drop(&mut self) {
        drop(self.lease.take());
        clean_if_idle(&self.path);
    }
}

fn clean_if_idle(path: &Path) {
    if let Err(error) = cleanup(path)
        && error.kind() != io::ErrorKind::NotFound
    {
        eprintln!("Kitrun could not clean {}: {error}", path.display());
    }
}

pub(crate) fn idle_lease(path: &Path) -> io::Result<Option<File>> {
    let lease = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if lease.try_lock().is_err() || child_may_be_alive(path)? {
        return Ok(None);
    }
    Ok(Some(lease))
}

fn cleanup(path: &Path) -> io::Result<()> {
    fs::symlink_metadata(path.join(OWNER))?;
    let Some(_lease) = idle_lease(path)? else {
        return Ok(());
    };
    let owner = fs::read_to_string(path.join(OWNER))?;
    if !crate::model::HARNESSES.contains(&owner.as_str()) || crate::history::has_pending(path) {
        return Ok(());
    }
    if owner == "codex" {
        crate::codex::oauth::reconcile(path)?;
    }

    // Grok may use a detached leader and a shared daemon. A socket entry is
    // enough to defer cleanup, even if it is stale or not yet accepting clients.
    if owner == "grok"
        && [
            EXTERNAL_LEADER,
            "grok-home/leader.sock",
            "grok-home/leader.sock.daemon",
        ]
        .iter()
        .any(|name| {
            !fs::symlink_metadata(path.join(name))
                .is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
        })
    {
        return Ok(());
    }
    let mut retained = false;
    for item in fs::read_dir(path)? {
        let item = item?;
        let name = item.file_name();
        if name == OWNER {
            continue;
        }
        let kind = item.file_type()?;
        if owner == "codex"
            && (kind.is_dir() || kind.is_symlink())
            && (name == "sessions" || name == "archived_sessions")
        {
            retained = true;
        } else if kind.is_dir() {
            fs::remove_dir_all(item.path())?;
        } else {
            fs::remove_file(item.path())?;
        }
    }
    fs::remove_file(path.join(OWNER))?;
    if !retained {
        fs::remove_dir(path)?;
    }
    Ok(())
}

fn child_may_be_alive(path: &Path) -> io::Result<bool> {
    let file = match File::open(path.join(CHILD)) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(5).read_to_end(&mut bytes)?;
    if bytes.is_empty() {
        return Ok(false);
    }
    let Ok(bytes) = bytes.try_into() else {
        return Ok(true);
    };
    let pid = libc::pid_t::from_ne_bytes(bytes);
    if pid <= 0 || unsafe { libc::kill(pid, 0) } == 0 {
        return Ok(true);
    }
    Ok(io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    #[test]
    fn grok_leader_keeps_private_config_and_shared_history() {
        let root = PathBuf::from("/tmp").join(format!("kr-{}", Uuid::new_v4().simple()));
        let run = root.join("run");
        let home = run.join("grok-home");
        let native = root.join("sessions");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir(&native).unwrap();
        fs::write(native.join("history"), "native").unwrap();
        std::os::unix::fs::symlink(&native, home.join("sessions")).unwrap();
        fs::write(run.join(OWNER), "grok").unwrap();
        fs::write(home.join("config.toml"), "fixture").unwrap();
        let socket = home.join("leader.sock.daemon");
        let leader = UnixListener::bind(&socket).unwrap();

        cleanup(&run).unwrap();
        assert!(home.join("config.toml").is_file());
        drop(leader);
        cleanup(&run).unwrap();
        assert!(home.join("config.toml").is_file());

        fs::remove_file(socket).unwrap();
        // Other tests can fork while cleanup holds its close-on-exec lock.
        // Retry like the next Kitrun launch while that child finishes exec.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            cleanup(&run).unwrap();
            if !run.exists() {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "run lease stayed busy"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(native.join("history").is_file());
        fs::remove_dir_all(root).unwrap();
    }
}
