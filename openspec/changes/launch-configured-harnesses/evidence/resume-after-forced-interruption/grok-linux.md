Ubuntu 24.04.5 aarch64, Grok 1.0.112, Kitrun f338fbb.

After SIGKILL during a blocked request, the same-ID resume delivered the earlier reply to the local provider.

```json
{
  "url": "/v1/messages",
  "model": "linux-other-grok",
  "credential": true,
  "markers": [
    "LINUX_AFTER_KILL_GROK"
  ],
  "selected": false,
  "alternate": false,
  "repo": false,
  "priorReply": true
}
```
