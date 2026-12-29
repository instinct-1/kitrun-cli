# Design board fixes and verification

The final Rust source in this review is `09b76fd`. The checks ran on macOS 27.3 arm64 and Ubuntu 24.04.5 arm64 with Rust 1.99.1 and disposable homes. The native sessions used loopback providers or native discovery. The [scenario disposition](disposition.md) and [platform matrix](pairings.md) identify the older builds and the outstanding checks.

| Board item | Implementation and observed result |
|---|---|
| Bundled installer identity | Native Codex 0.180.0 listed all three enabled installers. Their loaded files matched the embedded bytes after the fixture changed the init cache. A repository manifest that declared a reserved name stopped launch. Rust tests also cover configured profiles, aliases, variants and native sources. |
| Claude hook disablement | Claude 2.1.351 emitted the selected marker with hooks enabled. An empty selection and a disabled base emitted no marker. Nonempty selections conflicting with personal or project settings failed in preview and launch before Claude started. A string value for the boolean failed in both paths. These native checks ran on `96f4b78`. The subsequent source change affects saved resume selections. [Native controls and explicit arguments](claude-hook-disable-macos.md) |
| Preview and native arguments | Each adapter's invalid settings reached the same diagnostic through both entry points. Fixtures cover missing models, malformed native hook definitions and empty plugin directories. The Codex preview showed the configured model and reported a native override without printing its value. The recorder received the native model argument at launch. [Regression tests](../../../../tests/launch.rs) |
| Target selection and reset | Tests covered two disjoint target defaults and a saved logical model. A resumed Codex fixture restored personal defaults and repository skills. A second resume followed changed defaults. Explicit flags overrode resets. |
| Interrupted adoption and history | The exact-ID test saved selectors after a new completed turn on the resumed thread. A completed turn on a different thread did not qualify. A batch lookup checked 1,100 IDs in 29 ms in one local run. The picker handles invalid input and cancellation. |
| Run files | Tests covered credential and spawn failure, nonzero exit, live children, abandoned runs, Grok sockets and Codex rollout paths. External Grok leaders and unmarked directories can require manual inspection. [Retention rules](run-file-retention.md) |
| Installers | All three guides identify the source, changed files, activation and recovery steps. The native installer trial covered revision review, cancellation, backup and retry. [Installer trial and limits](installer-recovery/codex-macos.md) |
| Settings and onboarding | Unknown fields at the top level and inside harness and target definitions failed through both entry points. Init printed preview, bare launch, and admin commands for a detected harness. The README includes the two portable directory expressions. |
| Acceptance traceability | Each of the 60 scenarios has a verification entry and a disposition. A partial observation records its outstanding condition. |

## Candidate checks

- All 13 unit tests and 24 CLI integration tests passed on both platforms. The independent Linux verifier also passed all 11 recorder groups and both native Codex discovery groups. [Linux receipt](linux-09b76fd/README.md)
- On macOS, formatting, Clippy with warnings denied, and the locked release build passed.
- All 11 recorder assertion groups passed. Codex native discovery confirmed personal selection, repository precedence and repository exclusion. [Recorder](macos-1976c78/recording-checks.rb) and [native discovery](macos-6b59914/native-discovery.rb)
- Claude 2.1.351, Grok 1.0.112, Kimi 2.11.0 and OpenCode 2.6.7 completed overlapping native prompt sessions. The provider saw the selected skill for each session, and the corresponding hooks fired. Each picker resumed a conversation after SIGKILL and preserved the previous reply. The survivor continued after the other launch exited. Persistent fixture checksums matched. These checks passed independently on `96f4b78` and again on `09b76fd`. [Reproduction and independent observations](macos-96f4b78/README.md)

The [native Codex commit check](conventional-commit/codex-macos.md) passed. Archive still requires the remaining harness and platform checks, ordinary sign-in on authorized accounts, and independent acceptance of the complete candidate. [Open tasks](../tasks.md)
