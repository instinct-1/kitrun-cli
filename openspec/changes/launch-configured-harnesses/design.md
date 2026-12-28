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

## Remaining technical questions

- Determine each harness's supported configuration, authentication, skill, and hook discovery mechanisms. Verify that native sign-in survives a Kitrun launch.
- Determine how to observe the native thread ID early during interactive launch and preserve that association across interruption.
- Finalize JSONC field layouts, native skill name collisions across personal directories, and any profile-directory environment override.
- Define safe cleanup of temporary launch files while retaining native history dependencies.
- Decide how the guided installers handle existing destinations and interrupted installation.
