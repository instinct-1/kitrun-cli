use anyhow::{Context, Result, bail};
use semver::Version;
use serde::Deserialize;
use std::{
    env, fs,
    io::{self, IsTerminal, Read, Seek, Write},
    path::Path,
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const INDEX: &str = "https://index.crates.io/ki/tr/kitrun";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const AUTOMATION: &[&str] = &[
    "KITRUN_NO_UPDATE_CHECK",
    "KITRUN_AGENT_SESSION",
    "CI",
    "AGENT",
    "CODEX_CI",
    "CODEX_THREAD_ID",
    "CODEX_SESSION_ID",
    "CODEX_SANDBOX",
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "OPENCODE",
    "OPENCODE_CLIENT",
    "KIMI_CODE",
    "KIMI_SESSION_ID",
    "GROK_CLI",
    "GROK_SESSION_ID",
];

#[derive(Deserialize)]
struct Entry {
    vers: String,
    yanked: bool,
}

fn stable_version(index: &str) -> Result<Version> {
    let mut latest = None;
    for line in index.lines() {
        let entry: Entry = serde_json::from_str(line)?;
        let version = Version::parse(&entry.vers)?;
        if !entry.yanked && version.pre.is_empty() && latest.as_ref().is_none_or(|v| &version > v) {
            latest = Some(version);
        }
    }
    latest.context("crates.io lists no stable Kitrun release")
}

fn latest() -> Result<Version> {
    let response = Command::new("curl")
        .args([
            "-q",
            "--fail",
            "--silent",
            "--show-error",
            "--max-time",
            "3",
            "--proto",
            "=https",
            "--user-agent",
            concat!("kitrun/", env!("CARGO_PKG_VERSION")),
            INDEX,
        ])
        .output()
        .context("Checking crates.io requires curl")?;
    if !response.status.success() {
        bail!(
            "Checking crates.io failed: {}",
            String::from_utf8_lossy(&response.stderr).trim()
        );
    }
    stable_version(std::str::from_utf8(&response.stdout)?)
}

fn install(version: &Version) -> Result<()> {
    let exe = env::current_exe()?.canonicalize()?;
    let bin = exe.parent().context("Missing executable directory")?;
    let lease = fs::File::open(bin)?;
    lease
        .try_lock()
        .context("Another update is using the installation directory")?;
    // A second process can finish an update while this process waits for input.
    let active = Command::new(&exe).arg("--version").output()?;
    let active_version = std::str::from_utf8(&active.stdout)?
        .trim()
        .strip_prefix("kitrun ")
        .context("Cannot identify the installed Kitrun executable")?;
    if !active.status.success() {
        bail!("Cannot read the installed Kitrun version");
    }
    if Version::parse(active_version)?
        .cmp_precedence(version)
        .is_ge()
    {
        eprintln!("Kitrun {active_version} is already installed.");
        return Ok(());
    }

    let root = bin.parent().context("Missing installation root")?;
    let tracked = bin.ends_with("bin")
        && exe.file_name().is_some_and(|v| v == "kitrun")
        && root.join(".crates2.json").is_file();
    let staging = tempfile::Builder::new()
        .prefix(".kitrun-update-")
        .tempdir_in(bin)
        .with_context(|| format!("Cannot stage an update in {}", bin.display()))?;
    let install_root = if tracked { root } else { staging.path() };
    let work = tempfile::tempdir()?;
    let status = Command::new("cargo")
        .current_dir(work.path())
        .args([
            "install",
            "--locked",
            "--registry",
            "crates-io",
            "--version",
        ])
        .arg(format!("={version}"))
        .args(["--force", "--root"])
        .arg(install_root)
        .arg("kitrun")
        .status()
        .context("Updating Kitrun requires Cargo and a Rust toolchain")?;
    if !status.success() {
        bail!("Cargo could not install Kitrun {version} ({status})");
    }
    if !tracked {
        fs::rename(staging.path().join("bin/kitrun"), &exe)
            .with_context(|| format!("Replacing {}", exe.display()))?;
    }
    eprintln!("Installed Kitrun {version} at {}.", exe.display());
    Ok(())
}

pub fn explicit() -> Result<()> {
    let version = latest()?;
    if version.cmp_precedence(&Version::parse(CURRENT)?).is_gt() {
        install(&version)
    } else {
        eprintln!("Kitrun {CURRENT} is current (latest stable release: {version}).");
        Ok(())
    }
}

fn claim_check(state: &Path, now: u64) -> Result<bool> {
    fs::create_dir_all(state)?;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(state.join("update-check"))?;
    if file.try_lock().is_err() {
        return Ok(false);
    }
    let mut stamp = String::new();
    file.read_to_string(&mut stamp)?;
    if let Ok(last) = stamp.parse::<u64>()
        && now
            .checked_sub(last)
            .is_some_and(|age| age < Duration::from_hours(24).as_secs())
    {
        return Ok(false);
    }
    file.rewind()?;
    file.set_len(0)?;
    write!(file, "{now}")?;
    Ok(true)
}

fn confirm() -> Result<bool> {
    // A readable terminal in canonical mode has a complete line (or EOF) ready.
    let mut attributes = std::mem::MaybeUninit::uninit();
    if unsafe { libc::tcgetattr(libc::STDIN_FILENO, attributes.as_mut_ptr()) } != 0
        || unsafe { attributes.assume_init() }.c_lflag & libc::ICANON == 0
    {
        return Ok(false);
    }
    eprint!("Install now? [y/N] (Enter or wait 5 seconds to skip) ");
    io::stderr().flush()?;
    let mut input = libc::pollfd {
        fd: libc::STDIN_FILENO,
        events: libc::POLLIN,
        revents: 0,
    };
    // poll receives one valid descriptor for the duration of this call.
    if unsafe { libc::poll(&mut input, 1, 5000) } <= 0 || input.revents & libc::POLLIN == 0 {
        eprintln!();
        return Ok(false);
    }
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

pub fn offer() {
    if AUTOMATION.iter().any(|name| env::var_os(name).is_some())
        || !io::stdin().is_terminal()
        || !io::stdout().is_terminal()
        || !io::stderr().is_terminal()
    {
        return;
    }
    let Some(now) = SystemTime::now().duration_since(UNIX_EPOCH).ok() else {
        return;
    };
    if !crate::history::state_root()
        .and_then(|dir| claim_check(&dir, now.as_secs()))
        .unwrap_or(false)
    {
        return;
    }
    let Ok(version) = latest() else { return };
    if !version
        .cmp_precedence(&Version::parse(CURRENT).expect("Cargo package version"))
        .is_gt()
    {
        return;
    }
    eprintln!("Kitrun {version} is available (installed: {CURRENT}).");
    if confirm().unwrap_or(false) {
        match install(&version) {
            Ok(()) => eprintln!("Continuing this launch with Kitrun {CURRENT}."),
            Err(err) => eprintln!("Kitrun update failed: {err:#}. Continuing launch."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_yanks_and_prereleases_and_compares_numeric_components() {
        let entries = r#"{"vers":"1.10.0","yanked":false}
{"vers":"1.9.9","yanked":false}
{"vers":"2.0.0-rc.1","yanked":false}
{"vers":"3.0.0","yanked":true}"#;
        assert_eq!(stable_version(entries).unwrap().to_string(), "1.10.0");
        assert!(stable_version("").is_err());
        assert!(stable_version("invalid").is_err());
    }

    #[test]
    fn reserves_one_daily_attempt_and_recovers_from_clock_changes() {
        let state = tempfile::tempdir().unwrap();
        let claim = |now| claim_check(state.path(), now).unwrap();
        assert!(claim(10));
        assert!(!claim(10));
        assert!(!claim(86_409));
        assert!(claim(86_410));
        assert!(claim(1));
    }
}
