# Spec Delta

## Purpose

Users configure a machine once and reuse their own skill collections across harnesses.

## ADDED Requirements

### Requirement: Explicit onboarding

Kitrun SHALL require `kitrun init` before a harness launch. Init SHALL show how to preview, launch, and activate the bundled installers for a detected harness.

#### Scenario: Unconfigured launch

- **WHEN** a user runs `kitrun codex` without a settings file
- **THEN** Kitrun exits with a nonzero status, names `kitrun init`, and starts neither credentials nor Codex.

### Requirement: Separate content locations

Kitrun SHALL store `skillsDir` and `profilesDir` in `~/.config/kitrun/settings.jsonc`. It SHALL accept JSONC comments. Kitrun SHALL report unknown Kitrun fields and harness names before staging, credential retrieval, or native startup.

#### Scenario: Unknown setting

- **WHEN** a settings file contains an unknown field in a harness default or target definition
- **THEN** preview and launch identify the field and settings file. Both exit with a nonzero status.

#### Scenario: Default directories

- **WHEN** the user accepts the defaults during `kitrun init`
- **THEN** the settings point to `~/.config/kitrun/skills/` and `~/.config/kitrun/profiles/`. The profile directory contains `skills/`, `hooks/`, and `instructions/`.

#### Scenario: Dotfiles checkout

- **WHEN** the settings point to a skills root and a separate profile directory in a dotfiles checkout
- **THEN** Kitrun resolves skills and profiles from their respective configured locations.

### Requirement: Harness defaults

Kitrun SHALL apply the defaults configured for the selected harness on a bare launch.

#### Scenario: Default launch

- **WHEN** the user runs `kitrun codex` without selection flags
- **THEN** the session uses the configured Codex target, model, skills, hooks, and instructions.

### Requirement: Native configuration inheritance

Kitrun SHALL detect installed harnesses during `init` and report the native configurations it finds. Each harness SHALL inherit its native settings unless a Kitrun setting or launch flag overrides that category. Users MAY select a different native base configuration per harness.

#### Scenario: First launch on a configured machine

- **WHEN** a user accepts init defaults on a machine with a configured Codex installation
- **THEN** a bare Kitrun launch preserves the native sign-in, model, personal skills, hooks, and preferences.

#### Scenario: Unset and empty personal defaults

- **WHEN** a native personal hook is enabled and the Kitrun hook default changes from unset to an empty list
- **THEN** the unset default inherits the hook. The empty list disables personal hooks for the Kitrun launch only.

#### Scenario: Alternative base configuration

- **WHEN** the user explicitly selects a different native base for Codex
- **THEN** Kitrun uses that file for inherited settings and identifies the file and any overrides in the preview.

#### Scenario: First launch across four native configurations

- **WHEN** a configured Claude, Kimi, Grok, or OpenCode user adopts Kitrun with default settings
- **THEN** the first launch preserves the working native sign-in, model, permissions, personal content, and project instructions.

### Requirement: Configured paths

Kitrun SHALL expand a leading `~/`, `$NAME`, and `${NAME}` in `skillsDir`, `profilesDir`, and credential executable paths. It SHALL read variables from its startup environment and resolve relative paths against the directory containing `settings.jsonc`.

#### Scenario: Paths independent of the launch directory

- **WHEN** settings use environment or relative paths and the user launches from another repository
- **THEN** Kitrun finds the configured files, including paths containing spaces.

#### Scenario: Missing path variable

- **WHEN** a configured path references an unset or empty environment variable
- **THEN** launch and dry-run fail before starting the helper or harness. The error identifies the variable and the field.
