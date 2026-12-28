Build `5dde99a63839ce818338e7bbe60b58a7c220cde6eb23572f09300df236d8fc9b` (locked debug build)
on macOS 27.3 arm64 with Codex CLI 0.180.0. Each session used a disposable home and repository
with the repository OpenSpec skills and fixture personal settings.

Pass. Native Codex imported `import-fixture` into the configured skills directory.
Both `SKILL.md` and `resource.txt` matched the import source byte for byte. No profile
membership was requested or added for the import.

A separate native installer turn created `create-fixture/SKILL.md` from the approved
description and appended `create-fixture` once to the default skill profile. The
profile retained its comment and `tutor` entry. A fresh `-s profile:default` session
invoked `$create-fixture` and returned `KR_CREATED_91`.
