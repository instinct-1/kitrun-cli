Ubuntu 24.04 arm64, opencode 2.6.7, Kitrun 5dde99a.

The native child was killed while the provider held a pending request. The exact-ID resume sent this sanitized local-provider observation.

```json
{
  "url": "/v1/chat/completions",
  "model": "other-id",
  "credential": true,
  "markers": [
    "LINUX_STANDING_INSTRUCTION",
    "LINUX_OPENCODE_FIRST",
    "LINUX_OPENCODE_SECOND",
    "LINUX_OPENCODE_RESUME",
    "LINUX_BLOCK_OPENCODE",
    "LINUX_AFTER_KILL_OPENCODE"
  ],
  "selected": true,
  "alternate": false,
  "repo": true,
  "priorReply": true
}
```
