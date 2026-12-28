---
name: kitrun-install-instruction
description: Guide the user through importing or drafting an instruction profile and choosing standing or on-demand activation.
---

Ask for existing text, a local or GitHub source, or a description of the requested instruction. Ask what the harness should do and what observation would confirm it. Read KITRUN_PROFILES_DIR and KITRUN_SETTINGS from the launch environment.

1. Agree on a single profile name and review the instruction text with the user.
2. Write the text to KITRUN_PROFILES_DIR/instructions/<name>.md. If it exists, show the change and ask how to handle it. Use a temporary sibling file and rename the completed draft.
3. Ask whether the profile should apply on every launch or only when selected. For standing instructions, add the name once to standingInstructions in KITRUN_SETTINGS. Preserve unrelated settings and JSONC comments. For selectable instructions, the Markdown file supplies the profile.
4. Compare the output of kitrun <harness> --dry-run and kitrun <harness> -i <name> --dry-run. Report the saved file and its activation.
