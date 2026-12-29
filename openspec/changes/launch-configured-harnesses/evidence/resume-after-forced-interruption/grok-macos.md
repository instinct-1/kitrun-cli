macOS 27.3 arm64, Grok 1.0.112, Kitrun debug candidate with production source at `afe3b2f`. Native CLI prompt mode, disposable home and repository, synthetic credentials, loopback provider.

**Partial result. History recovery passed. The selected skill criterion failed in the observed provider context.** The first turn completed with `MAC_REPLY_MAC_FIRST`. After the provider received `MAC_BLOCK`, the verifier sent SIGKILL to the launch process group while the response was held. The Kitrun picker listed the original native ID and accepted entry 1. The next turn returned `MAC_REPLY_MAC_AFTER`. The beta hook fired, but the resumed conversational request contained alpha and no beta description.

```json
{
  "marker": "MAC_AFTER",
  "alpha": true,
  "beta": false,
  "prior": true,
  "first": true,
  "model": "claude-sonnet-4-6"
}
```

A subsequent candidate refreshed the current skill metadata in Grok's
launch-local system prompt. The verifier's same native picker scenario then
completed. The resumed provider request had alpha=true (historical selection),
beta=true (current selection), prior=true and first=true. The beta hook fired.

On Kitrun `96f4b78`, the macOS loopback rerun observed picker selection of the original native ID, the prior prompt and reply, and the newly selected beta skill and hook after SIGKILL. [Rerun observations](../macos-96f4b78/README.md)
