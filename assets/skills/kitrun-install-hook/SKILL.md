---
name: kitrun-install-hook
description: Guide the user through importing or creating a named native hook profile for one or more Kitrun harnesses.
---

Ask for the profile name, optional category path under KITRUN_PROFILES_DIR/hooks, supported harnesses, native event, and expected action. The user can provide existing native files or a GitHub repository. If multiple setups match, ask which to use. Read KITRUN_PROFILES_DIR from the launch environment.

1. Check the installed harness version and its supported event names. For each requested harness, choose a harmless test event and an observable result with the user.
2. Inspect the source in a temporary checkout or draft the minimal native definitions. Use KITRUN_PROFILES_DIR/hooks/<relative-profile-path>/<harness>/ for each native setup. For Claude, Codex, or Grok, supply hooks.json with a hooks object whose native event names map to matcher groups. For Kimi, supply hooks.toml with native [[hooks]] registrations. For OpenCode, put native JavaScript, TypeScript, or plugin package directories under opencode/plugins/ within the profile. Keep common scripts in hooks/<relative-profile-path>/scripts/. Use executable paths the native process can resolve from the project working directory.
3. Show the planned paths and native commands. If a destination exists, ask how to handle the conflict. Stage complete files in a temporary sibling and install them together. Preserve permissions on executable helpers.
4. Verify with kitrun <harness> -H hook:<relative-profile-path> --dry-run. With the user, trigger the event in a fresh session and confirm the requested action. Leave default profile membership as configured unless the user asks to change it.
