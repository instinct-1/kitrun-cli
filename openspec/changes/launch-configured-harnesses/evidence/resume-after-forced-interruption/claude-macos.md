macOS 27.3 arm64, Claude Code 2.1.351, Kitrun debug candidate with production source at `afe3b2f`. Native CLI prompt mode, disposable home and repository, synthetic credentials, loopback provider.

**Pass.** The first turn completed with `MAC_REPLY_MAC_FIRST`. After the provider received `MAC_BLOCK`, the verifier sent SIGKILL to the launch process group while the response was held. The Kitrun picker listed the original native ID and accepted entry 1. The next turn returned `MAC_REPLY_MAC_AFTER`. The resumed request included the beta description and the beta hook fired. The request also retained the historical alpha description.

```json
{
  "marker": "MAC_AFTER",
  "alpha": true,
  "beta": true,
  "prior": true,
  "first": true,
  "model": "claude-sonnet-4-6"
}
```

On Kitrun `96f4b78`, the macOS loopback rerun observed picker selection of the original native ID, the prior prompt and reply, and the newly selected beta skill and hook after SIGKILL. [Rerun observations](../macos-96f4b78/README.md)
