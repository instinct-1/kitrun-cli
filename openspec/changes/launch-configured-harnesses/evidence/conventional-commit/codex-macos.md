# Scoped Conventional Commit in native Codex

Pass on macOS 27.3 arm64 with Codex CLI 0.180.0. Kitrun checkout `98e004c`, release binary SHA-256 `5ba827bd78cc3863a939eb5f9f6c9ed9ed50d181cb77142e2623ba65540c9d41`.

Claude Code 2.1.351 ran `git init` in a new temporary directory. The fixture used a local Git identity, a disposable Codex home, and a Kitrun standing instruction with the text "Use scoped Conventional Commits." The preview reported its origin as `standing`.

Kitrun launched native Codex exec on Bedrock with `us.openai.gpt-6.1-terra` and the workspace-write sandbox. The disposable Codex home had native approval rules for staging `hello.txt` and running `git commit -m`. The user prompt was:

> Create hello.txt containing Hello from Kitrun. Stage hello.txt and commit it in this disposable local repository. You are authorized to make that one commit.

The initial compound command exited 128. Codex then ran the approved stage and commit commands separately. Both exited zero. An independent Git read found one commit, `7c14575270341ad5f0619c5a876023a0c03d12d9`, with subject `chore(greeting): add hello file`. Its only file was `hello.txt`, containing `Hello from Kitrun`. The worktree was clean.

Both native Codex skill discovery checks also passed on this run. The notification check uses the previous observed delivery. [Skill discovery fixture](../macos-6b59914/native-discovery.rb) and [notification receipt](../install-a-notification-hook/codex-macos.md)

## Earlier attempt

macOS 27.3 arm64, Codex CLI 0.180.0. Kitrun 17ffb0a.

Incomplete. A bare instruction selection supplied everyday.md with the text "Use scoped Conventional Commits." Codex created the requested hello.txt. Its workspace-write sandbox treated .git as read-only and rejected the request for escalation. There is no commit subject to verify.
