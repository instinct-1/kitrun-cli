---
title: Kitrun introduction
description: Launch and resume local coding agents with the skills, hooks, instructions, and model you choose for each session.
---

# Kitrun introduction

Launch and resume local coding agents with the skills, hooks, instructions, and model you choose for each session. Kitrun supports Claude Code, Codex, Kimi, Grok, and OpenCode.

```sh "First launch"
kitrun init
kitrun codex --dry-run
kitrun codex
```

A bare launch starts from the harness's native configuration. You can set defaults for each harness, then replace its personal skills or hooks for one session. Repository skills load automatically. Standing instructions, such as a commit convention, apply across launches.

## Choose a session

Once you have a design profile and a review instruction, preview a Claude session that uses both.

```sh "Preview a design session"
kitrun claude -s profile:ui-ux-designer -i review --dry-run
```

Use the preview to check the selected files, target and model. Remove `--dry-run` to start the native harness. Use `kitrun claude --resume` later to pick up a managed conversation in the same worktree.

## Guides

- [Getting started](getting-started.md) covers the release archives, first launch and migration from shell aliases.
- [Settings](profiles.md) shows how to define a profile, select a category and install new content.
- [Targets and credentials](targets.md) explains how to switch providers, regions and model IDs.
- [Conversation history](sessions.md) covers the worktree picker, exact IDs and resets.
- [Command reference](commands.md) lists the flags and their effects.
