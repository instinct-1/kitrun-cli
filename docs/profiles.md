---
title: Settings
description: Define skill profiles, select harness-specific variants and match categories with globs. Configure native hook profiles, set standing instructions and install content with the bundled guides.
---

# Settings

A skill profile lists skills to load together. A hook profile contains native registrations for each harness it supports. An instruction profile is a Markdown file containing text to add to the session.

## Skills {#skills}

Organise personal skills under `skillsDir` and profiles under `profilesDir`. This example uses the default directories.

```text
~/.config/kitrun/
  settings.jsonc
  skills/
    ui-ux/impeccable/SKILL.md
    ui-ux/design-taste/SKILL.md
    ui-ux/design-taste/codex/SKILL.md
  profiles/
    skills/ui-ux-designer.jsonc
    hooks/orca/codex/hooks.json
    instructions/commits.md
```

Save this array as `profiles/skills/ui-ux-designer.jsonc`.

```jsonc "profiles/skills/ui-ux-designer.jsonc"
["skill:ui-ux/impeccable", "skill:ui-ux/design-taste"]
```

Run `kitrun codex -s profile:ui-ux-designer --dry-run`. Codex loads the complete `design-taste/codex/` variant, including its resources. Claude uses the shared directory when it has no `claude/` variant. Every selected directory must contain its own `SKILL.md`.

Bare names inside a skill profile select individual skills. Include another profile with `profile:name`. Overlaps load once. Circular references stop the launch.

### Select by name or category

```sh
kitrun codex -s skill:socratic-tutor
kitrun claude -s 'skill:ui-ux/favorites/*'
kitrun codex -s 'skill:aws/**/rds*'
kitrun codex -s profile:ui-ux-designer --ignore repo-skills
```

Quote globs to pass them through the shell. A single `*` matches within one path segment. A complete `**` segment matches zero or more directories. The `aws/**/rds*` pattern selects names starting with `rds` at any depth under `aws/`.

Use a path when a basename is ambiguous. Use `skill:name` or `profile:name` when a personal skill and a profile share a name. Repository skills take precedence over personal copies. To select only repository skills, use `--skills=`. To suppress repository discovery as well, add `--ignore repo-skills`.

## Hooks {#hooks}

Place the native hook setup under `profiles/hooks/<name>/<harness>/`.

| Harness | File or directory |
| --- | --- |
| Claude, Codex, Grok | `hooks.json` |
| Kimi | `hooks.toml` with native `[[hooks]]` registrations |
| OpenCode | `plugins/` |

For example, `kitrun codex -H orca,logi-m4-buzzer --dry-run` loads two hook profiles. Kitrun stops before launch if a selected profile lacks the requested harness. An explicit hook list replaces personal hooks. Codex applies native approval to selected hook profiles on each launch.

## Instructions {#instructions}

Write your rule in `profiles/instructions/commits.md`. For example, ask the harness to use Conventional Commits. Set the standing instruction in `settings.jsonc` alongside your directory settings.

```jsonc "~/.config/kitrun/settings.jsonc"
{
  "skillsDir": "skills",
  "profilesDir": "profiles",
  "standingInstructions": ["commits"],
  "harnesses": {
    "codex": { "skills": ["profile:ui-ux-designer"] }
  }
}
```

Use `-i review` to add another instruction for one launch. Hook and instruction selectors also support category globs, such as `-H 'hook:desktop/**'` and `-i 'instruction:review/*'`.

## Install content interactively

Start `kitrun codex -s profile:kitrun-admin`. In the native skill interface, invoke `kitrun-install-skill`, `kitrun-install-hook` or `kitrun-install-instruction`. The guide asks for a source, destination and activation choices. You can supply a GitHub repository, a local source or a description. Review the proposed files and any changes to defaults before approving.
