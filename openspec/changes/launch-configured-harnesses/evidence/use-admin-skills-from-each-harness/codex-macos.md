Build `5dde99a63839ce818338e7bbe60b58a7c220cde6eb23572f09300df236d8fc9b` (locked debug build)
on macOS 27.3 arm64 with Codex CLI 0.180.0. Each session used a disposable home and repository
with the repository OpenSpec skills and fixture personal settings.

Codex coverage. All three admin skills requested the corresponding source, behavior,
or activation input, then installed fixtures in the configured personal roots when
given explicit fixture choices. Fresh Codex processes exercised the installed
skill, hook, and instruction profiles in separate launches. A bare native listing
and bare instruction turn confirmed that artifacts requiring explicit selection
remained inactive by default. The tester explicitly requested adding
`create-fixture` to the default skill profile and setting `standing-fixture`
as a standing instruction.

See the individual scenario receipts for native discovery, exact marker results,
Git fixture routing, and hook trust.

A fresh launch also selected all three artifacts together with
`-s skill:fixture-one -H notification-fixture -i selectable-fixture` and Codex's
per-invocation native hook trust option. Its reply contained `KR_STANDING_91`,
`KR_SELECTABLE_91`, and `KR_VARIANT_91`. It created a new hook marker after the
previous marker was moved aside. This receipt covers Codex on macOS.
