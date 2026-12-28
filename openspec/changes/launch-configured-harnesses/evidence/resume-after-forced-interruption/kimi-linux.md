Ubuntu 24.04 arm64, kimi 2.11.0, Kitrun 5dde99a.

The native child was killed while the provider held a pending request. The exact-ID resume sent this sanitized local-provider observation.

```json
{
  "url": "/v1/chat/completions",
  "model": "other-id",
  "credential": true,
  "markers": [
    "LINUX_STANDING_INSTRUCTION",
    "LINUX_KIMI_FIRST",
    "LINUX_KIMI_SECOND",
    "LINUX_KIMI_RESUME",
    "LINUX_BLOCK_KIMI",
    "LINUX_AFTER_KILL_KIMI"
  ],
  "selected": true,
  "alternate": false,
  "repo": true,
  "priorReply": true
}
```
