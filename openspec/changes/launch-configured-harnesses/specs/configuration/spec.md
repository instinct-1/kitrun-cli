# Spec Delta

## Purpose

Users configure a machine once and reuse their own skill collections across harnesses.

## ADDED Requirements

### Requirement: Explicit onboarding

Kitrun SHALL require `kitrun init` before a harness launch.

#### Scenario: Unconfigured launch

- **WHEN** a user runs `kitrun codex` without a settings file
- **THEN** Kitrun exits with a nonzero status, names `kitrun init`, and starts neither credentials nor Codex.

### Requirement: Separate content locations

Kitrun SHALL store `skillsDir` and `profilesDir` in `~/.config/kitrun/settings.jsonc`. It SHALL accept JSONC comments.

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
