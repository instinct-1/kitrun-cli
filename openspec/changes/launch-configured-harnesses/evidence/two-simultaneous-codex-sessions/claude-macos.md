macOS 27.3 arm64, Claude Code 2.1.351, Kitrun debug candidate with production source at `afe3b2f`. Native CLI prompt mode, disposable home and repository, synthetic credentials, loopback provider.

**Pass.** Two separate native conversations opened in one repository. The loopback provider held A's first response until B reached the provider and released B after A's launch exited. B completed its turn and a subsequent resume returned `MAC_REPLY_MAC_SURVIVOR`. A's native hook wrote only `alpha`. B's hook wrote only `beta` in both launches. Persistent fixture configuration checksums matched before and after.

```json
[
  {
    "marker": "MAC_CONC_A",
    "alpha": true,
    "beta": false,
    "model": "claude-sonnet-4-6"
  },
  {
    "marker": "MAC_CONC_B",
    "alpha": false,
    "beta": true,
    "model": "claude-sonnet-4-6"
  },
  {
    "marker": "MAC_SURVIVOR",
    "alpha": false,
    "beta": true,
    "model": "claude-sonnet-4-6"
  }
]
```

On Kitrun `96f4b78`, the macOS loopback rerun observed opposing skill markers and hooks during overlapping provider requests. B retained its previous reply and beta selection on resume after A exited. The persistent configuration checksums matched. [Rerun observations](../macos-96f4b78/README.md)
