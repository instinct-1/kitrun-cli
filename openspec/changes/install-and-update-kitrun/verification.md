## software-updates: Install Kitrun

### Scenario: Cargo installation
- **Surface:** Cargo and CLI
- **Drive:** Install the checkout and packaged source into separate temporary roots. Run init with a disposable home. Repeat the registry install after publication.
- **Pass:** Version output matches the manifest and init creates the bundled skills.
- **Evidence:** Package installation check and registry receipt in the results below.
- **Scope:** Distribution

## software-updates: Offer a stable release

### Scenario: Skip or accept
- **Surface:** Interactive terminal
- **Drive:** Supply a newer fixture release and answer Enter or yes in separate homes.
- **Pass:** Enter preserves the executable. Yes invokes the installer. The harness starts in both cases.
- **Evidence:** Terminal fixture results below.
- **Scope:** Automatic update

### Scenario: Unavailable registry
- **Surface:** Interactive terminal
- **Drive:** Make the lookup fail and launch twice.
- **Pass:** Both launches continue. Only the first attempts the lookup.
- **Evidence:** Terminal fixture results below.
- **Scope:** Automatic update

### Scenario: Unattended launch
- **Surface:** Harness CLI
- **Drive:** Launch with an agent marker, CI, redirected input, an opt-out or a dry run.
- **Pass:** The release lookup receives no call.
- **Evidence:** Automation checks below.
- **Scope:** Automatic update

## software-updates: Update the installed executable

### Scenario: Explicit update
- **Surface:** CLI
- **Drive:** Run the update command against a newer fixture version before init.
- **Pass:** The active installation receives the exact version.
- **Evidence:** Installer fixture results below.
- **Scope:** Installer

### Scenario: Current or newer installation
- **Surface:** CLI
- **Drive:** Supply equal, older, prerelease and yanked versions.
- **Pass:** The installer receives no call.
- **Evidence:** Version selection tests.
- **Scope:** Installer

### Scenario: Failed installation
- **Surface:** CLI
- **Drive:** Make the installer exit with an error.
- **Pass:** The update exits nonzero and the previous binary still runs.
- **Evidence:** Installer fixture results below.
- **Scope:** Installer

## Results for 0.2.0 on macOS arm64

- Installed with locked Cargo dependencies from both the checkout and the unpacked release package. Both binaries reported 0.2.0. Each initialized a clean home and wrote three installer skills.
- Ran the Rust suite. All 71 tests passed, including version selection, cooldown, explicit update before init, failed installation and successful replacement. Clippy passed with warnings denied.
- Ran a terminal fixture with a recording harness, installer and registry lookup. Confirmed Enter, yes, a five-second timeout, an unavailable registry and the daily cooldown. The harness ran in each case.
- Verified zero lookups for dry runs and terminal sessions with markers for Codex, Claude, OpenCode, Kimi, Grok, CI, Kitrun child sessions and the explicit opt-out.
- Cargo verified the package during a publish dry run. The actual upload stopped before publication because Cargo had no registry token. A registry installation remains pending.
