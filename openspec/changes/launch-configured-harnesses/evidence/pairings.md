# Harness and platform pairings

Historical native versions are listed per harness below. macOS observations used 27.3 arm64 where specified. Linux observations used Ubuntu 24.04.5 arm64. A pending cell requires a run and records no verified native version for that cell. Observed passes belong to the tested source only. Each link leads to the underlying fixture receipt.

For configured-machine and four-native-configuration checks, every pending cell requires an authorized ordinary native account, nonsecret identity comparison and before/after configuration checksums. The latter scenario reuses these four non-Codex rows only if the receipt includes all five markers from its acceptance plan.

Linux comparisons without a per-run build pin used the `392abad`–`5e18314` range. See the [recovered records](linux-native/README.md) for provider observations and worktree, outside and adoption picker dumps. The macOS loopback reruns for Claude, Kimi, Grok and OpenCode record concurrent requests, opposing skill and hook selections, and picker recovery on Kitrun `96f4b78`. [Fixture observations](macos-96f4b78/README.md)

## First launch on a configured machine

| Harness and historical version | macOS | Linux |
| --- | --- | --- |
| codex 0.180.0 | Pending | Pending |
| claude 2.1.351 | Pending | Pending |
| kimi 2.11.0 | Pending | Pending |
| grok 1.0.112 | Pending | Pending |
| opencode 2.6.7 | Pending | Pending |

## Two simultaneous sessions

| Harness and historical version | macOS | Linux |
| --- | --- | --- |
| codex 0.180.0 | Observed pass. [Receipt](two-simultaneous-codex-sessions/codex-macos.md) | Partial. Skills/list and hook. [Receipt](linux-native/README.md) |
| claude 2.1.351 | Observed pass on `96f4b78`. [Receipt](two-simultaneous-codex-sessions/claude-macos.md) | Partial. Opposing provider markers. [Receipt](linux-native/README.md) |
| kimi 2.11.0 | Observed pass on `96f4b78`. [Receipt](two-simultaneous-codex-sessions/kimi-macos.md) | Partial. Opposing provider markers. [Receipt](linux-native/README.md) |
| grok 1.0.112 | Observed pass on `96f4b78`. [Receipt](two-simultaneous-codex-sessions/grok-macos.md) | Pending |
| opencode 2.6.7 | Observed pass on `96f4b78`. [Receipt](two-simultaneous-codex-sessions/opencode-macos.md) | Partial. Opposing markers and separate isolation run. [Receipt](linux-native/README.md) |

## Worktree and directory lookup

| Harness and historical version | macOS | Linux |
| --- | --- | --- |
| codex 0.180.0 | Pending | Partial. Harness-filtered origin, sibling, outside and empty lists. [Receipt](worktree-and-directory-lookup/codex-linux.md) |
| claude 2.1.351 | Pending | Partial. Harness-filtered origin, sibling, outside and empty lists. [Receipt](worktree-and-directory-lookup/claude-linux.md) |
| kimi 2.11.0 | Pending | Partial. Harness-filtered origin, sibling, outside and empty lists. [Receipt](worktree-and-directory-lookup/kimi-linux.md) |
| grok 1.0.112 | Pending | Partial. Harness-filtered origin, sibling, outside and empty lists. [Receipt](worktree-and-directory-lookup/grok-linux.md) |
| opencode 2.6.7 | Pending | Partial. Harness-filtered origin, sibling, outside and empty lists. [Receipt](worktree-and-directory-lookup/opencode-linux.md) |

## Adopt a native conversation

| Harness and historical version | macOS | Linux |
| --- | --- | --- |
| codex 0.180.0 | Pending | Observed continuation and origin-only association. [Receipt](adopt-a-native-conversation/codex-linux.md) |
| claude 2.1.351 | Pending | Observed continuation and origin-only association. [Receipt](adopt-a-native-conversation/claude-linux.md) |
| kimi 2.11.0 | Pending | Observed continuation and origin-only association. [Receipt](adopt-a-native-conversation/kimi-linux.md) |
| grok 1.0.112 | Pending | Observed continuation and origin-only association. [Receipt](adopt-a-native-conversation/grok-linux.md) |
| opencode 2.6.7 | Pending | Observed continuation and origin-only association. [Receipt](adopt-a-native-conversation/opencode-linux.md) |

## Refresh or replace a saved profile

| Harness and historical version | macOS | Linux |
| --- | --- | --- |
| codex 0.180.0 | Partial. Recorder with exact SQLite fixture. [Receipt](refresh-or-replace-a-saved-profile/codex-macos.md) | Pending |
| claude 2.1.351 | Pending | Pending |
| kimi 2.11.0 | Pending | Pending |
| grok 1.0.112 | Pending | Pending |
| opencode 2.6.7 | Pending | Pending |

## Switch targets on resume

| Harness and historical version | macOS | Linux |
| --- | --- | --- |
| codex 0.180.0 | Pending | Partial. Native same-provider switch and provider rejection. [Receipt](switch-targets-on-resume/codex-linux.md) |
| claude 2.1.351 | Pending | Partial. Mapped resume reached provider. [Receipt](linux-native/README.md) |
| kimi 2.11.0 | Pending | Partial. Mapped resume reached provider. [Receipt](linux-native/README.md) |
| grok 1.0.112 | Pending | Partial. Mapped resume, build range only. [Receipt](linux-native/README.md) |
| opencode 2.6.7 | Pending | Partial. Mapped resume reached provider. [Receipt](linux-native/README.md) |

## Resume after forced interruption

| Harness and historical version | macOS | Linux |
| --- | --- | --- |
| codex 0.180.0 | Observed pass. [Receipt](resume-after-forced-interruption/codex-macos.md) | Partial. Exact-ID and prior reply. [Receipt](resume-after-forced-interruption/codex-linux.md) |
| claude 2.1.351 | Observed pass on `96f4b78`. [Receipt](resume-after-forced-interruption/claude-macos.md) | Partial. Exact-ID and prior reply. [Receipt](resume-after-forced-interruption/claude-linux.md) |
| kimi 2.11.0 | Observed pass on `96f4b78`. [Receipt](resume-after-forced-interruption/kimi-macos.md) | Partial. Exact-ID and prior reply. [Receipt](resume-after-forced-interruption/kimi-linux.md) |
| grok 1.0.112 | Observed pass on `96f4b78`. [Receipt](resume-after-forced-interruption/grok-macos.md) | Partial. Exact-ID and prior reply. [Receipt](resume-after-forced-interruption/grok-linux.md) |
| opencode 2.6.7 | Observed pass on `96f4b78`. [Receipt](resume-after-forced-interruption/opencode-macos.md) | Partial. Exact-ID and prior reply. [Receipt](resume-after-forced-interruption/opencode-linux.md) |

## Native harness matrix

| Harness and historical version | macOS | Linux |
| --- | --- | --- |
| codex 0.180.0 | Partial. TUI and prompt observed during interruption test; exec evidence separate. [Receipt](resume-after-forced-interruption/codex-macos.md) | Partial. Native turn recorded; TUI native-command transcript absent. [Receipt](native-harness-matrix/codex-linux.md) |
| claude 2.1.351 | Partial. Native prompt and Kitrun picker. [Receipt](macos-96f4b78/README.md) | Partial. Native TUI turn; command transcript incomplete. [Receipt](native-harness-matrix/claude-linux.md) |
| kimi 2.11.0 | Partial. Native prompt and Kitrun picker. [Receipt](macos-96f4b78/README.md) | Partial. Native TUI turn; command transcript incomplete. [Receipt](native-harness-matrix/kimi-linux.md) |
| grok 1.0.112 | Partial. Native prompt and Kitrun picker. [Receipt](macos-96f4b78/README.md) | Partial. Native TUI turn; command transcript incomplete. [Receipt](native-harness-matrix/grok-linux.md) |
| opencode 2.6.7 | Partial. Native prompt and Kitrun picker. [Receipt](macos-96f4b78/README.md) | Partial. Native TUI turn; command transcript incomplete. [Receipt](native-harness-matrix/opencode-linux.md) |

## Use admin skills from each harness

| Harness and historical version | macOS | Linux |
| --- | --- | --- |
| codex 0.180.0 | Observed historical pass. [Receipt](use-admin-skills-from-each-harness/codex-macos.md) | Partial. Native discovery only. [Receipt](use-admin-skills-from-each-harness/codex-linux.md) |
| claude 2.1.351 | Pending | Partial. Native discovery only. [Receipt](use-admin-skills-from-each-harness/claude-linux.md) |
| kimi 2.11.0 | Pending | Partial. Native discovery only. [Receipt](use-admin-skills-from-each-harness/kimi-linux.md) |
| grok 1.0.112 | Pending | Partial. Native discovery only. [Receipt](use-admin-skills-from-each-harness/grok-linux.md) |
| opencode 2.6.7 | Pending | Partial. Native discovery only. [Receipt](use-admin-skills-from-each-harness/opencode-linux.md) |
