<img src="https://instinct-1.github.io/kitrun-cli/brand/logo-readme.svg" width="72" height="72" alt="Kitrun logo">

# Kitrun

Launch and resume local coding agents with the skills, hooks, instructions, and model you choose for each session. Kitrun supports Claude Code, Codex, Kimi, Grok, and OpenCode.

Read the [documentation](https://instinct-1.github.io/kitrun-cli/) or download a [Linux or macOS release](https://github.com/instinct-1/kitrun-cli/releases).

## Install from crates.io

Install the package with a current stable Rust toolchain:

```sh
cargo install --locked --registry crates-io kitrun
```

## Install from source

From a checkout, use the pinned Rust toolchain:

```sh
mise install rust
mise exec -- cargo install --locked --path .
```

Both commands install Kitrun in Cargo's bin directory, usually `~/.cargo/bin`. Add that directory to `PATH`.

## Initialize and update

Install the harnesses you use and make their executables available on PATH. Git identifies worktrees. The sqlite3 CLI reads Codex and OpenCode thread indexes.

```sh
kitrun init
```

Run `kitrun update` to check crates.io and install a newer stable release. Updates require curl, Cargo and a Rust toolchain. Set `KITRUN_NO_UPDATE_CHECK=1` to disable automatic checks.

Init creates `~/.config/kitrun/settings.jsonc` and prints commands for a detected harness. With Codex installed, these commands work with the default Kitrun configuration.

```sh
kitrun codex --dry-run
kitrun codex
kitrun codex -s profile:kitrun-admin
```

If you keep your content in dotfiles, set both paths in `settings.jsonc`. Export `DOTFILES` on each machine. Kitrun expands the expressions at launch.

```jsonc "~/.config/kitrun/settings.jsonc"
{
  "skillsDir": "$DOTFILES/ai/shared/skills",
  "profilesDir": "$DOTFILES/ai/kitrun-profiles"
}
```

## Select session content

These examples assume you created the named personal profiles, skills, and target.

```sh
kitrun codex -s profile:ui-ux-designer -H orca,logi-m4-buzzer --dry-run
kitrun claude -s profile:ui-ux-designer -i review
kitrun codex -s skill:socratic-tutor --ignore repo-skills
kitrun codex --target br-runtime-us --model sol
```

Use `-s` for skills, `-H` for hooks, and `-i` for instructions. All three accept comma-separated names and repeated flags. Use `skill:name` or `profile:name` when a skill and a profile share a name. Repository skills take precedence by default. Arguments after `--` go to the native harness. Preview validates Kitrun selections. It reports when native arguments can change the result and omits their values. Each harness handles its own interactive approvals.

Kitrun discovers skills recursively under `skillsDir`. You can move a skill into a category and still select it by its unique name. Use a relative path if several skills have the same name. Quote globs in your shell so Kitrun receives the pattern unchanged.

```sh
kitrun codex -s 'skill:aws/*'               # direct skills in aws/
kitrun codex -s 'skill:ui-ux/favorites/*'   # direct skills in ui-ux/favorites/
kitrun codex -s 'skill:aws/db/rds*'         # names starting with rds in aws/db/
kitrun codex -s 'skill:aws/**/rds*'         # rds-prefixed skills anywhere under aws/
kitrun codex -H 'hook:aws/**/rds*' -i 'instruction:aws/**/rds*'
```

A complete `**` segment matches zero or more folders. Hook selectors resolve relative to `profilesDir/hooks/`. Instruction selectors resolve relative to `profilesDir/instructions/` and omit the `.md` suffix. The `hook:` and `instruction:` prefixes are optional on their respective flags. Each pattern expands in relative-path order, and the first occurrence determines registration or instruction order. A selected hook profile must support the requested harness.

Skill profiles accept skill selectors and explicit nested profiles, for example `["skill:aws/db/rds*", "impeccable", "profile:shared"]`. Bare names inside profiles select skills. Profile cycles stop the launch. Overlapping selections load a skill once. A pattern with no matches stops the launch. After choosing harness variants and applying repository precedence, different effective paths with the same native manifest name stop the launch.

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

Kitrun associates one native conversation with each launch. If you create another conversation inside the harness, use its exact native ID to adopt it. If Codex exposes multiple primary rollouts before Kitrun can identify the initial conversation, use an exact ID for each conversation you want to adopt.

Use `kitrun codex --resume` for the picker or pass the native thread ID to resume directly. On resume, `--reset skills,repo-skills` restores current personal skill defaults and repository discovery while retaining other saved choices. Later resumes follow the current defaults for those categories. You can also reset hooks, instructions, target, or model. Explicit flags take precedence over resets.

Codex reviews selected hook profiles through its native trust prompt on each launch. Kitrun creates a new hook file for each launch and does not carry selected-hook approvals forward.

For file-backed MCP OAuth, Kitrun stages credentials in the private Codex home and merges changes into the native store when Codex exits. The next Kitrun launch recovers changes from an interrupted wrapper once its Codex process exits. Overlapping launches see the credentials available at startup. If they change the same entry, Kitrun keeps the first update saved to the native store and reports the conflict.

## Build the documentation

Edit the Markdown in `docs/`. Run `mise exec -- bun install --frozen-lockfile`, then `mise exec -- bun run docs:dev` for a local preview. The Documentation workflow validates the site, builds the Summer template and publishes the generated site to GitHub Pages on changes to its inputs on `main`.

## Publish a release

Set the new version in `Cargo.toml`, update `Cargo.lock`, and commit both. Publish a stable GitHub Release with the matching tag, such as `v0.2.1`. The **Publish Rust crate** workflow tests the tagged source and publishes the crate with a short-lived credential. A rerun skips an already published version.

To test the package and crates.io authentication without publishing a version, run **Publish Rust crate** manually from GitHub Actions.

## License

[MIT](LICENSE)
