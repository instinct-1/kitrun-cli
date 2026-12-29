---
title: Conversation history
description: Find a conversation by worktree, resume by native ID and change what loads on the next turn.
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
