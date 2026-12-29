# Native macOS prompt and resume fixtures

Run on 2026-12-29 using macOS 27.3 (26C62) arm64 and Rust 1.99.1. The locked debug build used Kitrun source `96f4b78c58e883d2048e2a8ca135ba560ae672f7a251b62969ba5064cf6d2fa4` and produced binary SHA-256 `09f5b5c37208486ee2fdd5a231bf9e0ca399b936700d7869c20d677e30bee2f3`.

| Native executable | Version | Concurrent skill and hook isolation | Picker after SIGKILL |
| --- | --- | --- | --- |
| Claude Code | 2.1.351 | Pass | Pass |
| Grok | 1.0.112 (87734434fd21) | Pass | Pass |
| Kimi Code | 2.11.0 | Pass | Pass |
| OpenCode | 2.6.7 | Pass | Pass |

Each run used a fresh home and repository, synthetic credentials and a loopback provider. Native processes inherited an empty environment populated with fixture variables and the executable search path. The macOS sandbox allowed TCP loopback and returned `EPERM` for a direct external TCP probe. All successful prompt replies came from the fixture.

In the concurrency check, the provider held A until it saw B's request with the beta skill marker. It then held B until Kitrun's A launch exited. The provider saw alpha exclusively in A's conversational context and beta exclusively in B's and its follow-up resume. The resumed request also contained B's prior reply. Hook markers and checksums of the persistent fixture configuration matched expectations. Auxiliary requests from Grok and OpenCode could omit skill markers.

After a completed alpha turn, the provider held the next turn while the verifier killed the launch process group. The Kitrun picker listed the existing conversation and accepted entry 1. The beta turn included the first prompt, the prior reply and the beta skill marker. The beta hook fired. Grok's conversational requests included beta on this build, resolving the missing marker observed in the older run.

These runs exercised native prompt mode and the Kitrun picker. Full-screen terminal interfaces and harness-specific slash commands remain open in the native harness matrix. The runs did not use a signed-in account or a live provider.

Run from the repository root after `cargo build --locked` at the tested revision.

```sh
evidence=openspec/changes/launch-configured-harnesses/evidence/macos-96f4b78
for harness in claude grok kimi opencode; do
  sandbox-exec -f "$evidence/loopback.sb" /usr/bin/ruby "$evidence/native-fixture.rb" \
    "$harness" "$PWD/target/debug/kitrun"
done
```

[Sanitized provider and process observations](observations.jsonl)
