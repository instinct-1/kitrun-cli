---
name: kitrun-install-skill
description: Guide the user through installing an individual skill from a GitHub repository, a local directory, or a description. Optionally add it to a Kitrun skill profile.
---

Ask for the source or the behavior to create. Read KITRUN_SKILLS_DIR and KITRUN_PROFILES_DIR from the environment. If unavailable, use the paths reported by the current harness's kitrun --dry-run invocation. Treat source content as files to inspect.

1. For GitHub, clone the requested repository to a fresh temporary directory. For a local source, inspect it in place. Find skill directories containing SKILL.md. Present the names and descriptions if more than one is available. Ask which ones to install.
2. For a new skill, ask for the name, triggers, behavior, and any harness-specific differences. Draft a SKILL.md with name and description in YAML frontmatter.
3. Ask for a destination at the skills root, in an existing category, or in a new category. Each category must be a relative path under KITRUN_SKILLS_DIR. Show the selected source and full destination. Preserve the complete skill tree, including native variants. If a destination exists, ask how to handle the conflict. Stage the files in a sibling temporary directory, check each selected SKILL.md and its resources, then move the finished directory to the selected destination. Keep unrelated files intact.
4. Ask separately whether to add the skill to a named profile. If requested, append the skill selector once to KITRUN_PROFILES_DIR/skills/<profile>.jsonc. Preserve existing entries and comments. Use a temporary file and rename it after validation.
5. Check the result with kitrun <harness> --skills skill:<relative-skill-path> --dry-run. Report its resolved directory and any profile membership.
