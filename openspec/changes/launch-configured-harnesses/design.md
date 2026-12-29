# Design discussion

## Configuration and launch

Kitrun invokes the installed harness executable directly. The harness owns the terminal interface, shortcuts, and native commands. Kitrun resolves selections and prepares the launch environment.

During onboarding, report installed harnesses and their native configuration sources. Use the ordinary native configuration as the base unless the user selects a different one. For each category, apply the Kitrun default if set, then apply the launch selection. An explicitly empty personal hook list suppresses inherited personal hooks. A skill selection replaces personal skills for that launch. Repository skills and standing instructions follow their own inclusion rules. Dry-run shows the effective values and their sources.

A shared target can supply connection and credential settings to several harnesses. Each harness section owns its default model, model-name mappings, and credential variable bindings. Run credential helpers directly with a separate argument list during a real launch. Resolve path variables from the startup environment. Resolve relative paths against the settings file's directory.

## Proposed settings examples

With default onboarding, `~/.config/kitrun/settings.jsonc` contains only the two paths. They resolve relative to the settings file. Each omitted category inherits the harness configuration. Setting `harnesses.codex.hooks` to `[]` explicitly disables personal hooks on Kitrun launches.

```jsonc
{
  "skillsDir": "skills",
  "profilesDir": "profiles"
}
```

For a Bedrock setup, both targets below use the same credential helper. The existing native Codex profiles use Astra by default. Selecting `sol` changes the model for one launch. The example assumes an instruction profile at `instructions/everyday.md` inside the configured profile directory.

```jsonc
{
  "skillsDir": "$DOTFILES/ai/shared/skills",
  "profilesDir": "$DOTFILES/ai/kitrun-profiles",
  "standingInstructions": [
    "everyday"
  ],
  "credentialHelpers": {
    "bedrock": {
      "command": "$DOTFILES/ai/scripts/get-bedrock-api-key.sh",
      "args": []
    }
  },
  "harnesses": {
    "codex": {
      "defaultTarget": "br-runtime-global"
    }
  },
  "targets": {
    "br-runtime-global": {
      "provider": "amazon-bedrock-runtime",
      "region": "us-west-2",
      "harnesses": {
        "codex": {
          "env": {
            "AWS_BEARER_TOKEN_BEDROCK": {
              "helper": "bedrock"
            }
          },
          "defaultModel": "astra",
          "models": {
            "astra": "global.openai.gpt-6.2-astra",
            "sol": "global.openai.gpt-6.2-sol"
          }
        }
      }
    },
    "br-runtime-us": {
      "provider": "amazon-bedrock-runtime",
      "region": "us-west-2",
      "harnesses": {
        "codex": {
          "env": {
            "AWS_BEARER_TOKEN_BEDROCK": {
              "helper": "bedrock"
            }
          },
          "defaultModel": "astra",
          "models": {
            "astra": "us.openai.gpt-6.2-astra",
            "sol": "us.openai.gpt-6.2-sol"
          }
        }
      }
    }
  }
}
```

For `kitrun codex --target br-runtime-us --model sol -s socratic-tutor --dry-run`, the preview should identify:

- **Target and model** from the flags: `br-runtime-us`, `sol` resolved to `us.openai.gpt-6.2-sol`, region `us-west-2`.
- **Personal skill** from the flag: `socratic-tutor` and its selected directory. List the discovered repository skills with their own paths.
- **Instructions and hooks**: the resolved path to `everyday.md` plus the sources of inherited instructions and personal hooks.
- **Credential**: `AWS_BEARER_TOKEN_BEDROCK` from the resolved path to `get-bedrock-api-key.sh`, with no call to the helper.

The first live milestone uses the existing Bedrock launcher as the baseline. Compare the same target and exact model, then select one personal skill and check that a turn completes with that selection. Native account sign-in is a separate compatibility check on a configured test account.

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

## Selection precedence and resume

| Selection | Highest to lowest precedence |
|---|---|
| Target | Explicit target, saved target, harness default |
| Model on a target | Explicit model, saved model, target's default for this harness, harness-wide model on its default target |
| Personal skills and hooks | Explicit list, saved list, harness default, native discovery |
| Optional instructions | Explicit list, saved optional list. Standing and harness instructions also apply. |
| Repository skills | Include unless the current or saved selection excludes them. Reset `repo-skills` to restore inclusion. |

Use `--reset skills,hooks,instructions,repo-skills,target,model` with the desired subset during resume. Apply resets before explicit flags. To use a new target's default model on a saved thread, pass `--target NAME --reset model`. Codex 0.180.0 requires the native provider ID to match its thread.

Preview validates the Kitrun settings and adapter inputs used for launch. The checks run before credentials or staging. Arguments after `--` are native inputs and can change the result, including model choice and native settings sources. Preview reports their presence. Kitrun history stores the logical selections and native ID. The harness retains its own transcript.

Kitrun reads completed-turn markers for the exact resumed thread. A new marker or a successful native exit commits adoption or updated selectors. The picker retrieves native titles and last activity in batches where the native store supports them.

Each actual launch acquires a private directory and holds a lease while the harness uses it. Cleanup preserves indexed Codex transcripts at their original paths. A live process or an uncertain Grok leader defers cleanup. See the [per-harness retention and recovery rules](evidence/run-file-retention.md).

The bundled admin profile resolves the embedded installer files. A conflicting installer identity stops the launch. Installers review the source revision and material changes before approval. Replacements retain a restorable backup, and a retry finishes pending activation after checking installed content. [Installer recovery checks](evidence/installer-recovery/codex-macos.md)

The remaining acceptance work covers native account sign-in, the live two-platform matrix, and independent verification for archive. See the [scenario dispositions](evidence/disposition.md).

## Categorized skills

Build the personal skill index in memory from the configured skills root. Stop traversal at a shared manifest or a directory with a native variant manifest. Match qualified patterns against relative skill paths before choosing a harness variant. Retain logical selectors for resume so each launch reads the current directory tree.
