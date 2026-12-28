Build `5dde99a63839ce818338e7bbe60b58a7c220cde6eb23572f09300df236d8fc9b` (locked debug build)
on macOS 27.3 arm64 with Codex CLI 0.180.0. Each session used a disposable home and repository
with the repository OpenSpec skills and fixture personal settings.

Pass for selection and installation using a local Git fixture. Git's temporary `insteadOf`
configuration mapped the provided GitHub-form URL to a local repository, so the clone
exercised Git and installer behavior without contacting GitHub.

The installer listed `fixture-one` and `fixture-two`, identified the Codex variant in
`fixture-one`, and asked which to install. The follow-up chose `fixture-one` and declined
membership. The complete installed tree matched the fixture source, and `fixture-two`
was absent. A fresh `-s skill:fixture-one` turn opened the skill and replied
`KR_VARIANT_91`, the marker unique to the Codex variant. The bare native skill list
included the default profile's `tutor` and `create-fixture` but neither Git fixture skill.
The default profile listed only those two existing memberships.

A second check fetched skills/doc-coauthoring/SKILL.md from the public
anthropics/skills repository through the GitHub Contents API. With the source
and membership choice supplied, the Kitrun installer in an actual Codex session
copied the downloaded file byte for byte into the configured skills directory.
A fresh native skills/list returned doc-coauthoring with the explicit selector.
The bare native list omitted it.
