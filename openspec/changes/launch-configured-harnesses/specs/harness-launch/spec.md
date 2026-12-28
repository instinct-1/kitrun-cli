# Spec Delta

## Purpose

Users launch a native harness with a predictable connection and an isolated session configuration.

## ADDED Requirements

### Requirement: Supported launches

The Rust CLI SHALL launch Codex, Claude, Kimi, Grok, and OpenCode on macOS and Linux without shell aliases.

#### Scenario: Native harness matrix

- **WHEN** the user selects an installed, configured harness by its lowercase name
- **THEN** Kitrun starts the named harness in the user's current repository.

### Requirement: Target and model selection

Kitrun SHALL resolve `--model` within the selected `--target`. A target supplies connection and credential settings and maps stable model names to exact IDs. Switching targets SHALL preserve content selection.

#### Scenario: Target switch

- **WHEN** the user selects the same model name on different configured targets
- **THEN** Kitrun supplies each target's configured model ID and connection settings to the harness.

#### Scenario: Missing model mapping

- **WHEN** the selected target has no mapping for the requested model
- **THEN** Kitrun reports the model and target before credential retrieval or harness launch.

### Requirement: Command-backed credentials

Kitrun SHALL obtain configured environment values by executing the selected credential command at launch. It SHALL pass the result to the harness in the configured variable.

#### Scenario: Credential injection

- **WHEN** the selected target maps `AWS_BEARER_TOKEN_BEDROCK` to a credential command
- **THEN** the launched harness receives the returned value in that variable.

### Requirement: Launch preview

Kitrun SHALL show the resolved configuration and its sources with `--dry-run`. The preview SHALL omit secret values and exit without running credential commands or starting the harness.

#### Scenario: Side-effect-free preview

- **WHEN** the user requests a preview for a fully configured launch
- **THEN** the preview names the harness, target, exact model ID, skills and paths, hook and instruction sources, and credential command mapping.

### Requirement: Argument boundary

Kitrun SHALL forward arguments after `--` to the harness unchanged and in order. `-h` SHALL display launch help.

#### Scenario: Native flags and quoting

- **WHEN** an argument after `--` uses a flag name that Kitrun also recognizes
- **THEN** the harness receives that flag and its following value as native arguments.

### Requirement: Concurrent session isolation

Kitrun SHALL isolate each launch from other sessions in the same repository. Launching or closing a session SHALL preserve persistent harness settings.

#### Scenario: Two simultaneous Codex sessions

- **WHEN** two Codex sessions select different skills and hooks in the same repository
- **THEN** each retains its own selection, including after the other session exits.
