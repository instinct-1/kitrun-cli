# Spec Delta

## Purpose

Users add reusable skills, native hooks, and instructions through guided conversations inside a harness.

## ADDED Requirements

### Requirement: On-demand installer skills

Kitrun SHALL supply the `kitrun-admin` skill profile. It contains `kitrun-install-skill`, `kitrun-install-hook`, and `kitrun-install-instruction`. Kitrun SHALL reserve the bundled profile name and stage its three installers from embedded files. It SHALL stop on a competing definition and identify the conflicting source. The installers SHALL ask for the user's choices and use the configured directories.

#### Scenario: Activate administration skills

- **WHEN** the user selects `profile:kitrun-admin`
- **THEN** all three installers are available through the harness's native skill invocation mechanism.

#### Scenario: Use admin skills from each harness

- **WHEN** a user selects kitrun-admin in Claude, Kimi, Grok, or OpenCode
- **THEN** the native skill interface exposes the three guided installers and the installed content works on a fresh launch of that harness.

### Requirement: Skill installation

The skill installer SHALL accept a GitHub repository, local directory, or description of a new skill. It SHALL install the selected skill at the root or in a user-selected category under `skillsDir` and preserve harness variants. Profile membership requires a separate user selection.

#### Scenario: Choose from GitHub

- **WHEN** the source repository contains multiple skills
- **THEN** the installer asks which skill to install. The selected skill becomes available by name on the next launch.

#### Scenario: Import or create locally

- **WHEN** the user supplies a local directory or describes a new skill
- **THEN** the installer produces a loadable skill at the configured location.

### Requirement: Hook installation

The hook installer SHALL ask for the supported harnesses, event, and action. It SHALL import or create native setups under `profilesDir/hooks/<profile>/<harness>/`.

#### Scenario: Install a notification hook

- **WHEN** the user requests a Codex notification for a supported native event
- **THEN** the installed profile can be selected and triggers the requested action.

### Requirement: Instruction installation

The instruction installer SHALL accept existing text or help draft it. It SHALL save `profilesDir/instructions/<name>.md` and ask whether the instruction is standing or selectable.

#### Scenario: Choose instruction activation

- **WHEN** the user installs one standing instruction and one selectable instruction
- **THEN** both files exist and their activation follows the user's choices.

### Requirement: Installer source review

Before publishing or activating content, the installers SHALL show the source and destination, relevant file changes, executable code, symlink targets, and tools or commands that the content can invoke. GitHub imports SHALL identify and install from the reviewed URL, full commit ID, and selected paths. The installers SHALL obtain approval for the reviewed snapshot and refuse paths and links that escape the source or destination.

#### Scenario: Review a pinned GitHub import

- **WHEN** the user selects GitHub content that contains executable code or symlinks
- **THEN** the installer presents its commit ID, selected paths, file changes, scripts, link targets, and tool dependencies before publishing or activating the approved revision.

### Requirement: Installer conflicts and recovery

The installers SHALL let the user keep an existing destination, install under a different name, or replace with a recoverable backup. They SHALL preserve unrelated files and configuration, and SHALL stop for review when a conflicting edit makes the approved change stale. They SHALL retain enough information to recover publication and resume an approved activation after content installation without republishing identical content or duplicating an activation entry.

#### Scenario: Resolve an existing destination

- **WHEN** staged content differs from an existing destination
- **THEN** the installer shows the difference and lets the user keep, rename, or replace. Replacement preserves a restorable copy of the prior content and its permissions.

#### Scenario: Resume after content publication

- **WHEN** installation stops after publishing approved content and before applying approved profile membership or standing activation
- **THEN** a retry verifies the installed content and adds only the pending entry. Subsequent retries leave the content and activation entry in place. If a concurrent edit conflicts with the approved operation, the installer preserves it and asks the user to review the change.

### Requirement: Installer discovery and selector impact

Installers SHALL keep reviewed staging outside all live discovery paths on the destination filesystem. Before publication, they SHALL assess the proposed content and activation against existing standing selections, harness defaults, and saved skill profiles, including bare-name ambiguity and changed pattern expansion. Installers SHALL show changes, obtain approval for intended expansion or configuration changes, and stop if an existing configured selector would become ambiguous or fail.

#### Scenario: Pause with a broad selector

- **WHEN** an installation pauses for review with a valid staged entry and an existing selector matches the destination category
- **THEN** the live preview is unchanged until publication, and any proposed change in selector expansion is shown for approval.

#### Scenario: Install a duplicate leaf name

- **WHEN** a proposed entry makes an existing configured bare selector ambiguous
- **THEN** the installer shows the affected selection and offers qualification or another destination before publication.

### Requirement: Hook default activation review

Before setting a harness hook default, the hook installer SHALL show the existing and proposed full setting and its resolved effect. It SHALL explain that setting a list when the setting was unset replaces inherited personal hooks and obtain approval of the full resulting list.

#### Scenario: Activate a default hook

- **WHEN** a user requests default activation for a harness whose hooks setting is unset
- **THEN** the installer presents the replacement of inherited personal hooks before approval and verifies the resulting bare preview after activation.
