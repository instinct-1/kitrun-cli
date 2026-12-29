# Spec Delta

## Purpose

Users add reusable skills, native hooks, and instructions through guided conversations inside a harness.

## ADDED Requirements

### Requirement: On-demand installer skills

Kitrun SHALL supply the `kitrun-admin` skill profile. It contains `kitrun-install-skill`, `kitrun-install-hook`, and `kitrun-install-instruction`. The installers SHALL ask for the user's choices and use the configured directories.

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
