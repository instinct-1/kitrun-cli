# Target defaults per harness

**Pass on the recorded build.** Kitrun `6b59914`, macOS 27.3 arm64. Dry runs used the real Kitrun CLI with a recording Codex shell fixture on PATH. Neither helper nor fixture ran.

Bare Codex resolved target first, model alias one and exact ID codex-first. Claude on first resolved alias two and exact ID claude-first. Codex on second resolved alias other and exact ID codex-second. All three previews resolved TEST_TOKEN to the same command, defined once by the shared helper. Both bindings under first resolved provider fixture-a. The second resolved fixture-b.

[Reproduction and build identity](../macos-6b59914/README.md) · [Output](../macos-6b59914/recording-output.txt)
