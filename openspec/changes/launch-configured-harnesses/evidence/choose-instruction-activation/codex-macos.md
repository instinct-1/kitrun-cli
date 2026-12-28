Build `5dde99a63839ce818338e7bbe60b58a7c220cde6eb23572f09300df236d8fc9b` (locked debug build)
on macOS 27.3 arm64 with Codex CLI 0.180.0. Each session used a disposable home and repository
with the repository OpenSpec skills and fixture personal settings.

Pass. The installer asked for the text or source, profile name, expected result,
and activation. It imported `standing-fixture.md` byte for byte and added
`standing-fixture` to `standingInstructions`. It drafted `selectable-fixture.md`
without adding it to that list. The bare preview listed the standing profile, and
the explicit preview also listed the selectable profile.

The same fresh-turn prompt requested both markers with an `ABSENT` fallback.
The bare turn replied `KR_STANDING_91 ABSENT`. The `-i selectable-fixture` turn
returned `KR_STANDING_91` followed by `KR_SELECTABLE_91`.
