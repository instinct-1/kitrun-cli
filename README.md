# Kitrun

Kitrun launches Claude, Codex, Kimi, Grok, and OpenCode with the personal skills, hooks, instructions, and model you select. Each launch uses the installed harness and its native conversation history.

## Build and initialize

Install the harnesses you use and make their executables available on PATH. Git identifies worktrees. The sqlite3 CLI reads Codex and OpenCode thread indexes.

```sh
mise install
mise exec -- cargo build --release --locked
./target/release/kitrun init
```

Put the resulting binary on PATH to use the examples below. Init creates `~/.config/kitrun/settings.jsonc` and reports the installed harnesses. To keep profile definitions in dotfiles, run `kitrun init --profiles-dir "$DOTFILES/ai/kitrun-profiles"` at first setup. Edit the settings file to change either directory later.

## Select session content

```sh
kitrun codex -s profile:ui-ux-designer -H orca,logi-m4-buzzer --dry-run
kitrun claude -s profile:ui-ux-designer -i review
kitrun codex -s skill:socratic-tutor --ignore repo-skills
kitrun codex --target br-runtime-us --model sol
kitrun codex --resume
kitrun codex --resume <native-thread-id>
kitrun opencode -- run "Summarize this project"
```

Use `-s` for skills, `-H` for hooks, and `-i` for instructions. All three accept comma-separated names and repeated flags. Use `skill:name` or `profile:name` when a skill and a profile share a name. Repository skills take precedence by default. Arguments after `--` go to the native harness. Each harness handles its own interactive approvals.

A bare launch inherits native settings. A configured default or a launch selection replaces that category of personal skills or hooks. An empty default list clears the category. Standing instructions apply alongside additional instructions.

## Configure profiles

The default layout is:

```text
~/.config/kitrun/
  settings.jsonc
  skills/
    impeccable/SKILL.md
    design-taste-frontend/SKILL.md
    design-taste-frontend/codex/SKILL.md
  profiles/
    skills/ui-ux-designer.jsonc
    hooks/orca/codex/hooks.json
    instructions/everyday.md
```

A skill profile is a JSONC array of names, for example `["impeccable", "design-taste-frontend"]`. When a skill has a subdirectory named after the harness, that directory supplies the complete skill. Put its resources there alongside its SKILL.md.

A hook profile contains a native setup for each supported harness. Claude, Codex, and Grok use a hooks.json file. Kimi uses hooks.toml with native `[[hooks]]` registrations. OpenCode uses a plugins directory. Selecting a profile that lacks the requested harness fails before launch.

Set `standingInstructions` to an array such as `["everyday"]` in settings.jsonc. Set harness-specific defaults under `harnesses.codex`, `harnesses.claude`, and the other harness names. Path settings support `~/`, `$NAME`, and `${NAME}`. Relative paths resolve from the settings file. The design includes a complete configuration for named targets, model mappings, and credential helpers. [Settings example](openspec/changes/launch-configured-harnesses/design.md)

To install content interactively, launch `kitrun codex -s profile:kitrun-admin` and invoke `kitrun-install-skill`, `kitrun-install-hook`, or `kitrun-install-instruction` through the harness skill interface. These skills ask about the source, destination, and activation preferences.

The resume picker lists Kitrun sessions for the current harness and worktree. An explicit native ID can adopt a conversation into Kitrun. Keep Kitrun's state directory and the harness history files when moving a machine. Codex's native index can refer to conversation files in Kitrun's state directory.
