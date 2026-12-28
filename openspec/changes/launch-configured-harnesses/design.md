# Design discussion

## Configuration and launch

Kitrun invokes the installed harness executable directly. The harness owns the terminal interface, shortcuts, and native commands. Kitrun resolves selections and prepares the launch environment.

During onboarding, report installed harnesses and their native configuration sources. Use the ordinary native configuration as the base unless the user selects a different one. For each category, apply the Kitrun default if set, then apply the launch selection. An explicitly empty personal hook list suppresses inherited personal hooks. A skill selection replaces personal skills for that launch. Repository skills and standing instructions follow their own inclusion rules. Dry-run shows the effective values and their sources.

A shared target can supply connection and credential settings to several harnesses. Each harness section owns its default model, model-name mappings, and credential variable bindings. Run credential helpers directly with a separate argument list during a real launch. Resolve path variables from the startup environment. Resolve relative paths against the settings file's directory.

## Codex history and isolation

Give each launch its own Codex configuration home. Use a shared native history location and retain each launch's native session files at their original paths. Store the native thread ID as soon as it is available, together with its worktree or non-Git launch directory and Kitrun selections. Kitrun uses this association for its picker. Codex stores and restores the conversation.

A managed resume restores saved selections and resolves the current definitions. An explicit flag overrides that selection. Adopting an accessible native thread uses current Kitrun defaults plus explicit flags. Record the adoption in the original worktree after resume succeeds.

## Native Codex experiments

The following observations apply to Codex 0.180.0 on macOS. Tests used disposable repositories, synthetic messages, and a local model endpoint.

| Experiment | Observation |
|---|---|
| Resume by native thread ID after replacing a skill | The resumed request contained the previous user message and reply. Codex sent the new skill listing. The old listing remained in the earlier conversation context. |
| Two simultaneous app-server processes in the same worktree | Separate configuration homes supplied distinct skills and native marker hooks. One session excluded a repository skill by path. Closing the first session preserved the second session's skill list and hook behavior. |
| Shared native history | With a shared CODEX_SQLITE_HOME, a third configuration opened both threads and continued one by ID. Moving the original launch directories caused a missing-source-rollout error. Restoring their sessions/ directories at the original paths restored resume. |
| Interrupted interactive run | The installed Codex TUI completed a marked turn. After a forced kill during the next turn, its native resume picker found the thread from another configuration home. The resumed request included the completed marker, reply, and new skill. A fresh turn completed. |

These tests establish native behavior. Acceptance still requires the Kitrun launcher, its managed picker, and a first-run comparison on an already configured account.

## Claude, Kimi, Grok, and OpenCode adapters

All adapters must implement the same worktree picker, exact-ID adoption, profile refresh, and last-completed-turn recovery. Key the managed record by harness and native session ID. Resume from the original working directory when the native harness scopes lookup to that directory. A native list can include unmanaged conversations. Filter it against Kitrun records for the picker and check native existence before adoption.

The following interfaces were inspected on macOS using the installed executables' version and help output. The dotfiles supplied configuration examples. The versions identify the inspection baseline. Live acceptance on both operating systems remains pending for all four harnesses.

| Harness | Native launch and content | History and verification |
|---|---|---|
| Claude Code 2.1.351 | `--settings` adds a settings overlay. `--setting-sources` selects user, project, or local sources. `--plugin-dir` loads session plugins. Neither a blanket safe mode nor disabling all slash commands satisfies selective skill loading. Preserve user sign-in and managed policy. | `--session-id <uuid>` can assign an ID at launch. `--resume <id>` continues it. The CLI describes system-prompt snapshots on resume. Verify that a fresh turn sees edited instructions while preserving the thread. |
| Kimi Code 2.11.0 | Repeated `--skills-dir` replaces native user **and project** skill discovery. Supply the resolved set, including eligible repo skills. `--model` selects a configured Kimi alias. Bind it to the target's exact provider ID. | `session list --all --json` exposes native summaries. `--session <id>` resumes. Kimi disallows combining resume with `--agent` or `--agent-file`. Verify current instruction delivery, hook registration, and history retention without relying on those flags for resume. |
| Grok 1.0.112 | `inspect --json` reports discovered configuration. The local setup uses Grok TOML and Claude-compatible sources. Check discovery and actual hook execution. A custom leader socket is available for testing isolation. | `--session-id <uuid>` assigns a UUID to a new session. `--resume` accepts an ID or title. Use the native ID. Verify that resuming an older thread leaves the worktree intact. |
| OpenCode 2.6.7 | The TUI offers `--standalone` for a private server. Verify concurrent targets while the ordinary background service is running. Use `debug config` and `debug paths` to locate native configuration and state in the fixture. Exercise the selected native event plugin in the live session. | `session list` lists top-level sessions in the current project. `--session <id>` also creates a session if the ID is absent. Confirm the existing native ID in its project before invoking resume. Verify that a failed lookup leaves both lists intact. |

## Remaining technical questions

- Verify the inspected interfaces against live fixture sessions. Establish how each adapter preserves native sign-in, suppresses unselected personal content, applies native hook definitions, and retains history across interruption.
- Determine how to observe the native thread ID early during interactive launch and preserve that association across interruption.
- Finalize JSONC field layouts, native skill name collisions across personal directories, and any profile-directory environment override.
- Define safe cleanup of temporary launch files while retaining native history dependencies.
- Decide how the guided installers handle existing destinations and interrupted installation.
