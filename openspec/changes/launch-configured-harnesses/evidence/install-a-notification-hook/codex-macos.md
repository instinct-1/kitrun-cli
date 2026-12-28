Build `5dde99a63839ce818338e7bbe60b58a7c220cde6eb23572f09300df236d8fc9b` (locked debug build)
on macOS 27.3 arm64 with Codex CLI 0.180.0. Each session used a disposable home and repository
with the repository OpenSpec skills and fixture personal settings.

Pass with explicit native hook trust. The installer asked for a profile name, target
harness, native event, and observable test action. It installed
`hooks/notification-fixture/codex/hooks.json` for `Stop`, with an `osascript`
notification titled `Kitrun acceptance` and body `KR_NOTIFY_91`. The preview
resolved the profile without creating the fixture marker. No hook default was added.

A fresh `-H notification-fixture` Codex exec turn completed but created no marker
without native hook trust. Repeating with Codex's per-invocation
`--dangerously-bypass-hook-trust` option for the inspected fixture hook completed
and created the marker conditional on successful `osascript` exit. A read-only
query limited to the exact fixture title and body found one delivered record in
the macOS Notification Center database. The record's presented flag was unset.
