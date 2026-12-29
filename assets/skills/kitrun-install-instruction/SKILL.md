---
name: kitrun-install-instruction
description: Guide the user through importing or drafting an instruction profile and choosing standing or on-demand activation.
---

Ask for existing text, a local or GitHub source, or a description of the requested instruction. Ask what the harness should do and what observation would confirm it. Read KITRUN_PROFILES_DIR and KITRUN_SETTINGS from the launch environment.

1. Agree on a profile name and an optional category under instructions/. Review the instruction text with the user.
2. Write the text to KITRUN_PROFILES_DIR/instructions/<relative-profile-path>.md. If it exists, show the change and ask how to handle it. Use a temporary sibling file and rename the completed draft.
3. Ask whether the profile should apply on every launch or only when selected. For standing instructions, add the relative profile path once to standingInstructions in KITRUN_SETTINGS. Preserve unrelated settings and JSONC comments. For selectable instructions, the Markdown file supplies the profile.
4. Compare the output of kitrun <harness> --dry-run and kitrun <harness> -i instruction:<relative-profile-path> --dry-run. Report the saved file and its activation.
