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
- Cargo verified the package during a publish dry run. Published 0.2.0 on crates.io. Installed it by name into an empty Cargo root. The registry binary initialized a clean home and reported that 0.2.0 was current.

## software-updates: Publish future stable releases

### Scenario: Matching stable release
- **Surface:** Release workflow
- **Drive:** Check a matching tag against a registry response for an absent version. Repeat for a published version.
- **Pass:** Only the absent version selects upload.
- **Evidence:** Release workflow preflight check.
- **Scope:** Distribution

### Scenario: Tag mismatch
- **Surface:** Release workflow
- **Drive:** Use a release tag different from the manifest version.
- **Pass:** Preflight fails before acquiring a publishing credential.
- **Evidence:** Release workflow preflight check.
- **Scope:** Distribution

### Scenario: Rehearse publication
- **Surface:** GitHub Actions and crates.io
- **Drive:** Dispatch the workflow from main.
- **Pass:** Package verification and trusted authentication succeed. The upload step is skipped.
- **Evidence:** Workflow run recorded below.
- **Scope:** Distribution

Verified the preflight against absent and published versions, a mismatched tag, and an HTTP 503 response. The manual Linux run passed the test suite, built the package, obtained a short-lived crates.io token and skipped the upload. [GitHub Actions run 52471155212](https://github.com/instinct-1/kitrun-cli/actions/runs/52471155212)

Executed the Introduction command against a disposable Codex thread index with matching profiles. The preview selected the three expected skills and resolved the requested model.
