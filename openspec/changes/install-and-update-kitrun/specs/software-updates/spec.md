## Purpose

Users can install Kitrun from a checkout or the public registry and update the executable in use.

## ADDED Requirements

### Requirement: Install Kitrun
The package SHALL support a locked Cargo installation from source and from crates.io.

#### Scenario: Cargo installation
- **WHEN** a user installs the package with Cargo and runs `kitrun init`
- **THEN** the executable creates the settings and installs the bundled administration skills.

### Requirement: Offer a stable release
Kitrun SHALL check for a newer stable release at most once per 24 hours before an eligible interactive harness launch.

#### Scenario: Skip or accept
- **WHEN** the registry has a newer stable release that is available for installation
- **THEN** Kitrun shows both versions and asks whether to install it. Enter or five seconds without a response skips the update. The harness launch continues.

#### Scenario: Unavailable registry
- **WHEN** an automatic lookup fails or times out
- **THEN** Kitrun continues the launch and delays its next automatic lookup.

#### Scenario: Unattended launch
- **WHEN** an agent marker, CI marker, explicit opt-out, redirected stream, or dry run identifies an unattended launch
- **THEN** Kitrun skips the automatic lookup and prompt. It continues immediately.

### Requirement: Update the installed executable
The command `kitrun update` SHALL check the registry immediately, including before onboarding. It SHALL install only a newer stable version.

#### Scenario: Explicit update
- **WHEN** a user requests an update and a newer version exists
- **THEN** Kitrun uses Cargo to install that exact version at the active executable's location.

#### Scenario: Current or newer installation
- **WHEN** the installed version meets or exceeds the latest stable version
- **THEN** Kitrun reports the result and keeps the executable.

#### Scenario: Failed installation
- **WHEN** the build or installation fails
- **THEN** the explicit command reports failure and the old executable remains usable.

### Requirement: Publish future stable releases
A published stable GitHub Release SHALL trigger Cargo publication for the matching manifest version. The workflow SHALL use a short-lived crates.io credential.

#### Scenario: Matching stable release
- **WHEN** a maintainer publishes a stable release with a matching version tag
- **THEN** the workflow tests the tagged code and publishes the package if that version is absent.

#### Scenario: Tag mismatch
- **WHEN** the release tag differs from the manifest version
- **THEN** the workflow stops before publication.

#### Scenario: Rehearse publication
- **WHEN** a maintainer starts the workflow manually
- **THEN** it tests packaging and registry authentication without uploading a version.
