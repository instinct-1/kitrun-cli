---
title: Command reference
description: Look up the launch flags, accepted values and native argument boundary. Diagnose ambiguous names, empty glob matches and unsupported hook profiles.
---

# Command reference

Use `kitrun <harness> [options] [-- native-arguments]` with `claude`, `codex`, `kimi`, `grok` or `opencode`. Use `kitrun <harness> --help` for the installed version's options.

| Command or flag | Effect |
| --- | --- |
| `kitrun init [--profiles-dir PATH]` | Create the settings and directory structure. Run once per setup. |
| `kitrun update` | Check crates.io now and install a newer stable Kitrun release. |
| `-s, --skills LIST` | Replace personal skills for this session. Select individual skills or profiles. |
| `-H, --hooks LIST` | Replace personal hooks with the selected native hook profiles. |
| `-i, --instructions LIST` | Add instruction profiles to the standing and harness-default instructions. |
| `--ignore repo-skills` | Exclude repository skills from this launch. |
| `--target NAME` | Select a named provider configuration. |
| `--model NAME` | Resolve a short model name on the selected target. |
| `--dry-run` | Print the resolved plan without fetching credentials or starting the harness. |
| `--resume [THREAD_ID]` | Open the worktree picker or resume the exact native thread. |
| `--reset LIST` | On resume, restore current defaults for skills, hooks, instructions, target or model. Reset `repo-skills` to restore discovery. |
| `--` | Pass the remaining arguments to the native harness. |
| `-h, --help` | Show help. Use uppercase `-H` for hooks. |

`--skills`, `--hooks` and `--instructions` accept repeated flags and comma-separated names. An omitted skills or hooks flag inherits configured defaults or the native personal setup. An explicit empty value, such as `--hooks=`, clears that personal category for this launch.

## Diagnose a launch

| Message or symptom | What to check |
| --- | --- |
| Kitrun asks for initialisation | Run `kitrun init` under the account that will launch the harness. |
| A short skill name is ambiguous | Select `profile:name`, `skill:name` or a qualified path such as `skill:aws/db/rds`. |
| A pattern matches nothing | Quote the pattern. Check its path relative to the appropriate root. |
| A hook profile does not support a harness | Add that harness's native setup under the profile, or choose another profile. |
| A native argument changes the previewed model | Inspect arguments after `--`. The harness interprets these itself. |
| Grok reports overlapping sources | Check whether a personal and a repository path resolve to the same file, or whether both use the same vendor-wide hook switch. |
