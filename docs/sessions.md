---
title: Conversation history
description: Find a managed conversation by worktree or adopt one by native ID. Override or reset saved selections and learn what happens to run files after exit or interruption.
---

# Conversation history

Kitrun associates a managed launch with a native conversation ID. Open the picker from anywhere in the same Git worktree. Outside Git, the picker uses the launch directory.

```sh
kitrun codex --resume
kitrun codex --resume "$THREAD_ID"
```

The picker lists managed conversations for the selected harness. An exact ID can open an accessible native conversation from a different directory. Kitrun uses its recorded working directory. After a successful adoption the conversation appears in its original worktree's picker.

## Change a resumed session

Kitrun remembers the selected names and resolves their current files. To use another profile for the next turn, override it on resume. To follow your current defaults again, reset that category.

```sh
kitrun codex --resume "$THREAD_ID" -s profile:ui-ux-designer --dry-run
kitrun codex --resume "$THREAD_ID" -s profile:ui-ux-designer
kitrun codex --resume "$THREAD_ID" --reset skills,repo-skills
```

Explicit flags take precedence over resets. Other saved categories keep their settings. A reset affects future selections. The original messages remain in the native conversation.

## Keep history when moving machines

Keep both the native harness data and Kitrun's state directory. Kitrun uses `$XDG_STATE_HOME/kitrun`, or `~/.local/state/kitrun` by default. Codex's native index can reference rollout files under Kitrun's state directory.

One native conversation is associated with each launch. If you start another thread through a native command, use its exact ID to adopt it. A live writer can prevent a second resume of the same conversation. Wait for it to finish before retrying.

## Run directories and cleanup

For a real launch, Kitrun creates a private `runs/<uuid>/` directory under its state directory. For Codex, Kitrun points the child process's `CODEX_HOME` at that directory. It writes the resolved settings there and links files that Codex shares across sessions. Other adapters use their own native configuration paths, flags and environment variables. The harness runs in your working directory and inherits your filesystem permissions.

Kitrun waits for the harness to exit. A hung harness has no automatic timeout. Try the native interrupt or quit command first. If the child survives the wrapper, a lock and a recorded process ID protect its run files. On the next real launch, Kitrun checks for completed native turns and retries cleanup of idle runs.

Ordinary exits require no manual cleanup. Keep the `runs/` directory when clearing caches or moving machines. Codex can still reference the `sessions/` and `archived_sessions/` subdirectories. Grok can retain a run while a leader socket or external leader marker remains.
