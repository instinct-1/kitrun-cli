# Run file retention

| Harness | Run files | Native history |
| --- | --- | --- |
| Codex | Generated config, instructions, hooks, skills and other private home entries | The original paths of `sessions` and `archived_sessions` stay in place. The native SQLite store remains shared. |
| Claude | Generated settings, hooks and content | Native home and project transcripts |
| Kimi | Generated config, hooks, content and SessionStart capture | Native session store |
| Grok | Generated prompt and private home, when used | Sessions in the native home, linked from the private home |
| OpenCode | Generated config, hooks and content | Native XDG data store |

Kitrun attempts cleanup when it leaves a launch and checks abandoned managed runs on the next actual launch. The launcher and inheriting native processes hold a run-directory lock. Before executing the native command, the child records its PID so the check also covers a native child that closes the lock descriptor. An existing PID or an unreadable PID record defers deletion. PID reuse can postpone deletion. The lock covers helpers that inherit the descriptor. A helper that deliberately drops the descriptor needs a separate lifecycle check, as Grok does for its private leader.

For Grok, Kitrun defers removal while the private socket or its daemon socket exists. A stale socket can remain after forced termination. Verify the leader and any helpers have stopped before removing the stale socket so the next launch can clean the run. A private home used with a native `--leader-socket` override requires manual cleanup after its leader and helpers stop. Existing unmarked run directories require manual inspection because they may contain native history or belong to a process launched by an earlier Kitrun version. Never move or remove Codex rollout paths that the native store still references.

## macOS verification

- Codex CLI 0.180.0 completed a turn against a local fixture provider. The exact-ID resume sent the original prompt, its completed reply and the new prompt to the fixture. The run lease temporarily remained held after the client exited. A later launch removed its config and retained the indexed rollout at the original path.
- Grok 1.0.112 ran `kitrun grok -s '' -- agent leader` in a disposable home. It created the private `grok-home/leader.sock`. Terminating only Kitrun and launching again left the socket and config intact. After the native leader shut down and removed the socket, the next launch removed the remaining run files.
- Automated fixtures cover normal and nonzero exits, credential-helper and spawn failures, cleanup after launcher interruption, a live and stale Grok socket, and Codex session and archive retention.
