Build `5dde99a63839ce818338e7bbe60b58a7c220cde6eb23572f09300df236d8fc9b` (locked debug build)
on macOS 27.3 arm64 with Codex CLI 0.180.0. Each session used a disposable home and repository
with the repository OpenSpec skills and fixture personal settings.

Pass. The native Codex app-server `skills/list` response from `kitrun codex -s profile:kitrun-admin`
included `kitrun-install-hook`, `kitrun-install-instruction`, and `kitrun-install-skill`.
The same request from `kitrun codex -s skill:tutor` included `tutor` and no `kitrun-install-*`.
Both listings included the repository OpenSpec skills. In a live native turn, invoking
`$kitrun-install-skill` produced this prompt:

> Send the GitHub repository URL or local directory path for the skill you want to install.
> To create a new skill, provide its name, when it should trigger, what it should do,
> and any harness-specific differences.
