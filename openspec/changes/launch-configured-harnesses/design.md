# Design discussion

## Agreed boundaries

The machine settings identify the skills root, profile directory, and harness defaults. A profile can travel with a dotfiles checkout. The target owns credential and model mappings. A skill or hook profile can therefore work across target changes.

Dry-run and launch must agree about selected files, native registrations, and the exact model ID. Only a real launch retrieves credentials. A session must preserve the settings of concurrent sessions and the user's persistent harness configuration.

Each harness variant supplies a complete skill directory. Hook authors supply native hook definitions for the harnesses they support. The installer skills use the same paths and selection rules as a normal launch.

## Technical discussion

- **Codex isolation.** Which native configuration and discovery mechanisms expose exactly the selected skills and hooks while preserving repository instructions and credentials? Use the concurrent-session and repository-exclusion scenarios to compare options.
- **Harness compatibility.** Which native file formats, settings, and invocation mechanisms apply to each supported harness version? Establish the Codex baseline first.
- **Configuration contract.** Agree on JSONC structures for targets, defaults, models, and credential commands. Decide how relative paths resolve and whether to support a profile-directory environment override.
- **Session lifetime.** Decide how child processes, signals, and interrupted cleanup interact with any temporary configuration.
- **Installation.** Decide how to identify skills in a GitHub source, handle existing destinations, and recover from an interrupted install.
