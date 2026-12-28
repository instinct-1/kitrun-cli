# Proposal

## Why

Launching a coding harness currently requires a shell alias, shared steering files, and a machine-wide collection of skills. A user needs to select a small working set for one session and see exactly what will load.

## What Changes

- Introduce Kitrun, a Rust CLI for macOS and Linux. Support Codex, Claude, Kimi, Grok, and OpenCode.
- Keep machine settings separate from reusable profiles. Select skills, hooks, instructions, connection targets, and models per launch.
- Provide guided installers as on-demand skills. Start live verification with Codex on macOS.

## Capabilities

### New Capabilities

- `configuration` owns explicit onboarding, paths, and harness defaults.
- `session-content` owns skill resolution, repository precedence, native hooks, and instructions.
- `harness-launch` owns target and model resolution, credentials, previews, native arguments, and isolation.
- `guided-installation` owns the three installer skills and the files they create.

## Impact

Users can keep their existing skill directories, credential helpers, and native hook definitions. The initial installer skills support migration as a guided operation. Automatic conversion of shell aliases and a cross-harness hook translation language are outside v1.
