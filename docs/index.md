---
title: Kitrun introduction
description: Launch and resume local coding agents with the skills, hooks, instructions, and model you choose for each session.
---

# Kitrun introduction

Launch and resume local coding agents with the skills, hooks, instructions, and model you choose for each session.

Supported coding harnesses:

- Claude Code
- Codex
- Kimi
- Grok
- OpenCode
- More to come. To add another harness, [open a pull request](https://github.com/instinct-1/kitrun-cli/pulls).

## Why

A harness with hundreds of installed skills can spend context on their names and descriptions before you ask your first question. Global instructions take up context too. Tools such as Orca and Supacode can install hooks that run even on days when you do not use those tools.

For a UI design review, load the design skills and the review checklist. Leave the AWS skills and deployment instructions for infrastructure work. Enable the Orca hooks when you want Orca involved. Kitrun lets you save those choices in profiles and apply them to one session. Shared conventions, such as conventional commits, can stay in your standing instructions.

## First launch

```sh "First launch"
kitrun init
kitrun codex --dry-run
kitrun codex
```

A bare launch starts from the harness's native configuration. You can set defaults for each harness, then replace its personal skills or hooks for one session. Repository skills load automatically. Standing instructions, such as a commit convention, apply across launches.

## Choose a session

Preview a resumed Codex session with all launch options. Substitute an existing thread ID and selectors from your setup.

```sh "Preview a configured Codex session"
kitrun codex \
  --resume "$THREAD_ID" \
  --reset model \
  --target br-runtime-us --model sol \
  --skills profile:ui-ux-designer,skill:socratic-tutor \
  --skills 'skill:aws/**/rds*' \
  --hooks orca,logi-m4-buzzer \
  --instructions review,testing \
  --ignore repo-skills \
  --dry-run \
  -- --no-alt-screen
```

The explicit model wins over the reset. To use the target's default model, omit `--model sol`. The skill selections combine a profile, one named skill and a recursive glob. The two hook profiles must support Codex. Standing instructions still apply.

Remove `--dry-run` to launch. Kitrun passes everything after `--` to Codex. For a new conversation, omit both `--resume` and `--reset`. For the worktree's conversation picker, use `--resume` without an ID.

## Guides

- [Getting started](getting-started.md) covers the release archives, first launch and migration from shell aliases.
- [Settings](profiles.md) shows how to define a profile, select a category and install new content.
- [Targets and credentials](targets.md) explains how to switch providers, regions and model IDs.
- [Conversation history](sessions.md) covers the worktree picker, exact IDs and resets.
- [Command reference](commands.md) lists the flags and their effects.
