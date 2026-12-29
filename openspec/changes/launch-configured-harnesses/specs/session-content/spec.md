# Spec Delta

## Purpose

Each session exposes the skills, hooks, and instructions selected for the current task.

## ADDED Requirements

### Requirement: Skill selection

Kitrun SHALL accept individual skills and skill profiles through `-s` or `--skills`. A skill profile is a JSONC list in `profilesDir/skills/<name>.jsonc`. Explicit selections replace default skill selections for this launch. Kitrun SHALL accept repeated flags and comma-separated names and load each resulting skill once.

Profile members MAY explicitly reference other profiles with `profile:`. Bare members select skills. Kitrun SHALL reject profile cycles and report the chain.

#### Scenario: Limited selection

- **WHEN** the user selects `socratic-tutor` with OpenSpec skills in the repository
- **THEN** the harness exposes the tutor and repository skills. An unselected personal AWS skill is absent.

#### Scenario: Overlapping profiles

- **WHEN** the user selects two profiles and an individual skill with overlapping names in their expanded lists
- **THEN** the session contains the union of the selected skills.

#### Scenario: Ambiguous selector

- **WHEN** an unqualified name matches both a personal skill and a profile
- **THEN** Kitrun stops and names the explicit `skill:` and `profile:` alternatives.

### Requirement: Repository precedence

Kitrun SHALL include repository skills automatically. Repository skills take precedence by name. `--ignore repo-skills` SHALL exclude repository skills for the current launch.

#### Scenario: Repository collision and exclusion

- **WHEN** a selected skill and a repository skill share a name
- **THEN** the repository copy loads by default. With `--ignore repo-skills`, the selected personal copy loads and repository-only skills are absent.

### Requirement: Complete harness variants

For skills under the configured skills root, Kitrun SHALL select `<skillsDir>/<relative-skill-path>/<harness>/` when present. Otherwise it SHALL use `<skillsDir>/<relative-skill-path>/`. The selected directory SHALL contain `SKILL.md` and supply its own resources.

#### Scenario: Shared and specialized copies

- **WHEN** a skill has a Codex variant and a shared copy with distinct resources
- **THEN** Codex uses only the variant. A harness without a variant uses the shared copy.

#### Scenario: Broken override

- **WHEN** the Codex subdirectory exists but lacks `SKILL.md`
- **THEN** Kitrun stops before launch and identifies the incomplete variant path.

### Requirement: Native hook selection

Kitrun SHALL accept native hook profiles through `-H` or `--hooks`, including repeated flags and comma-separated names. Explicit selections replace default hook profiles. Kitrun SHALL load `profilesDir/hooks/<profile>/<harness>/` and preserve registrations in profile order. The harness controls execution order.

#### Scenario: Claude hook disablement

- **WHEN** Claude settings disable all hooks and the user selects an empty personal hook list
- **THEN** the Kitrun overlay preserves disablement. A nonempty selection fails during preview and launch and identifies the conflicting settings file.

#### Scenario: Multiple registrations

- **WHEN** two selected profiles register hooks for the same native event
- **THEN** Kitrun emits both registrations in selection order. Hooks unique to the default profile are absent.

#### Scenario: Unsupported hook

- **WHEN** a selected hook profile lacks a directory for the requested harness
- **THEN** Kitrun exits nonzero before launch and names the hook profile and harness.

#### Scenario: Grok overlapping discovery sources

- **WHEN** Grok discovers native and Claude-compatible personal customizations and a Kitrun launch selects explicit skills and hooks
- **THEN** only the requested personal content is active, and each selected hook registration fires once per matching event.

### Requirement: Standing and optional instructions

Kitrun SHALL include standing instructions on every launch. `-i` and `--instructions` SHALL add named Markdown profiles from `profilesDir/instructions/<name>.md`. Kitrun SHALL accept repeated flags and comma-separated names.

#### Scenario: Conventional Commit

- **WHEN** standing instructions require scoped Conventional Commits and the user supplies no instruction flags
- **THEN** Codex receives the standing instructions and follows the convention in the acceptance session.

#### Scenario: Additional instruction profiles

- **WHEN** the user selects several instruction profiles
- **THEN** the harness receives the standing instructions and each selected profile.

### Requirement: Selection during migration

Kitrun SHALL accept a native personal skill by name without requiring a copy in `skillsDir`. An explicit skill or hook selection SHALL replace only its personal category. Repository skill precedence and standing instructions still apply.

#### Scenario: Narrow a native session

- **WHEN** the user selects one native personal skill immediately after onboarding
- **THEN** the session retains its repository skills and inherited configuration for other categories.

#### Scenario: Claude customization sources

- **WHEN** a Claude launch selects a personal skill, a native hook profile, and additional instructions
- **THEN** Claude receives the selected content along with repository skills and standing instructions. Its unrelated settings and applicable managed policy remain effective.

#### Scenario: Kimi explicit skill directories

- **WHEN** a Kimi session selects personal skills and the repository supplies other skills
- **THEN** Kimi receives the effective combination, including repository precedence and the --ignore repo-skills choice.

### Requirement: Categorized skill discovery

Kitrun SHALL discover personal skills recursively under the configured skills root. Discovery SHALL stop at each skill directory, including a skill supplied only as harness variants. A unique directory name SHALL select a skill at any depth. Qualified skill paths and glob patterns SHALL match skill directories relative to the skills root. Each `*` within a path segment SHALL match zero or more characters in that segment. Skill profiles SHALL accept these selectors.

#### Scenario: Select skills by category and prefix

- **WHEN** the user selects `skill:aws/*`, `skill:ui-ux/favorites/*`, or `skill:aws/db/rds*`
- **THEN** Kitrun loads matching skills at the specified depth. It applies the harness variant and repository precedence to each selected skill.

#### Scenario: Resolve conflicting or empty selections

- **WHEN** a short name identifies multiple personal skills, or two effective paths supply the same native manifest name after variant selection and repository precedence
- **THEN** Kitrun stops before launch and lists the conflicting paths.
- **WHEN** a glob has no matching skill
- **THEN** Kitrun stops before launch and reports the pattern.

### Requirement: Recursive selectors across content types

Kitrun SHALL support a complete `**` path segment for skills, hooks, and instructions. It SHALL match zero or more category directories. Kitrun SHALL discover hooks under the hook profile root and instructions under the instruction profile root. Instruction selectors SHALL use names without the Markdown extension. Each pattern SHALL expand in relative-path order. Kitrun SHALL apply each selected hook or instruction once, at its first occurrence.

#### Scenario: Match profiles across category depths

- **WHEN** the user supplies `-s 'skill:aws/**/rds*' -H 'hook:aws/**/rds*' -i 'instruction:aws/**/rds*'`
- **THEN** each selector matches names starting with rds directly under aws and in its subdirectories.
- **THEN** an unmatched selector or a matched hook that lacks the selected harness stops the launch.
