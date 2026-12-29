# Spec Delta

## Purpose

Users launch a native harness with a predictable connection and an isolated session configuration.

## ADDED Requirements

### Requirement: Supported launches

The Rust CLI SHALL launch the installed Codex, Claude, Kimi, Grok, or OpenCode executable directly on macOS and Linux. It SHALL retain the native interactive interface and its commands.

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

Kitrun SHALL show the resolved configuration and its sources with `--dry-run`. The preview SHALL omit secret values and exit without running credential commands or starting the harness. Preview and launch SHALL run the same read-only adapter checks before creating private files. If native arguments follow `--`, preview SHALL report their presence and explain that the harness can override Kitrun selections. Kitrun SHALL omit native argument values from preview and managed records.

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

#### Scenario: Two simultaneous sessions

- **WHEN** two sessions of the same harness select different skills and hooks in the same repository
- **THEN** each retains its own selection, including after the other session exits.

#### Scenario: OpenCode provider isolation

- **WHEN** two OpenCode sessions select different targets in the same repository while the ordinary background service is running
- **THEN** each session uses its own credentials, exact model, skills, and native hook behavior. The existing service retains its configuration.

### Requirement: Run file retention

Kitrun SHALL remove disposable files from a private launch once it can determine the launcher, native process, and its tracked helpers have released the launch. Kitrun SHALL preserve native history and keep Codex session and archive paths in place. Later launches SHALL check for abandoned managed runs. If ownership or process use is uncertain, Kitrun SHALL retain the affected run files for manual inspection.

#### Scenario: Dispose of a private launch

- **WHEN** preparation or process start fails, or the native process exits and its helpers have released the run
- **THEN** Kitrun removes the disposable run files and leaves native history accessible at its original paths.

#### Scenario: Recover an abandoned run

- **WHEN** a later launch finds a managed run whose launcher was interrupted
- **THEN** Kitrun removes disposable files only after the native process and tracked helpers release the run. A Grok leader socket defers removal.

### Requirement: Shared targets and harness defaults

A target SHALL support shared provider and credential settings. Each supported harness SHALL have its own model mappings, default model, and credential variable binding. A harness MAY select a default target. Kitrun SHALL choose the first available model name in this order: explicit selection, saved selection, target default for this harness. The harness-wide model MAY supply a fallback on its configured default target.

#### Scenario: Target defaults per harness

- **WHEN** the user omits the model name on a new launch with a configured target
- **THEN** Kitrun selects that target's default model for the harness.

#### Scenario: Unsupported target for harness

- **WHEN** the selected target has no definition for the requested harness
- **THEN** Kitrun names the target and harness and stops before credential retrieval.

#### Scenario: Kimi resolves a native model alias

- **WHEN** the selected Kitrun target maps a stable model name to a provider model through Kimi configuration
- **THEN** Kimi uses the intended provider, exact model ID, and credential binding.

### Requirement: Credential helper invocation

Kitrun SHALL execute the resolved `command` directly with the configured `args` as separate arguments. It SHALL remove the trailing line ending from successful output. A failing helper SHALL prevent harness launch.

#### Scenario: Literal arguments and helper failure

- **WHEN** the configured helper takes an argument containing spaces or shell metacharacters
- **THEN** Kitrun preserves the argument and supplies the returned value without its trailing line ending. On failure it identifies the helper and variable.

### Requirement: Resume picker and adoption

`kitrun <harness> --resume` SHALL list that harness's managed threads newest first, with title, last activity, and target. The picker SHALL match the Git worktree root, or the launch directory outside Git. `--resume <thread-id>` SHALL open the exact accessible native conversation for that harness from any directory.

#### Scenario: Worktree and directory lookup

- **WHEN** a user requests the picker from a repository subdirectory or outside Git
- **THEN** the picker shows only managed threads for that worktree or non-Git launch directory. An empty result exits with an explanation.

#### Scenario: Adopt a native conversation

- **WHEN** the user supplies an accessible unmanaged native session ID from another directory
- **THEN** Kitrun resumes that thread with the selected harness's current defaults and explicit flags. After success the original worktree's picker includes it.

#### Scenario: Exact native identity

- **WHEN** a requested ID is unknown or belongs only to another harness
- **THEN** Kitrun reports the missing conversation for the requested harness. It opens no existing or new conversation.

### Requirement: Resume selections

Kitrun SHALL restore saved target, model name, and content selections on resume in each supported harness. It SHALL resolve them against current files. An explicit launch flag overrides the corresponding selection.

#### Scenario: Refresh or replace a saved profile

- **WHEN** a saved hook profile changes or disappears between launches
- **THEN** Kitrun loads the edited definition. If resolution fails, it reports the missing profile before launch and allows an explicit replacement.

#### Scenario: Reset a saved selection

- **WHEN** the user supplies `--reset` during resume with one or more category names
- **THEN** Kitrun clears the saved values for those categories before applying explicit flags. Later resumes use current defaults for the cleared categories. Other saved categories remain active. Resetting `repo-skills` restores repository discovery.

#### Scenario: Switch targets on resume

- **WHEN** the user overrides the target without specifying a model
- **THEN** Kitrun keeps the saved model name if the new target supports it. Otherwise it stops and lists the available names. For an existing Codex thread with a recorded provider ID, Kitrun refuses a configured provider change before launch.

#### Scenario: Claude refreshes instructions on resume

- **WHEN** a selected instruction changes after a completed Claude turn
- **THEN** the resumed Claude session keeps the conversation and receives the current instruction for its next turn.

### Requirement: Interrupted conversation history

Kitrun SHALL associate a managed launch with its native thread ID as soon as the harness exposes it. After interruption, the last completed turn SHALL remain resumable without a clean exit. On adoption or resume, Kitrun SHALL save selections when it observes a new completed turn on that exact thread. A successful native exit also confirms an eligible thread. An interruption before either event SHALL preserve the previous record.

#### Scenario: Create another thread inside a managed launch

- **WHEN** the user starts another thread with a native command after Kitrun identifies the initial thread
- **THEN** the picker keeps the initial association. The user can adopt the additional thread by its exact accessible ID.
- **WHEN** multiple primary Codex rollouts appear before Kitrun can identify the initial thread
- **THEN** Kitrun reports the ambiguity. The user can adopt each thread by its exact accessible ID.

#### Scenario: Resume after forced interruption

- **WHEN** a harness process terminates while a later turn is in progress
- **THEN** the Kitrun picker can reopen the same conversation and continue from its completed history.
