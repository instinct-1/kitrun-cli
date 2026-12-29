# Claude hook disable on macOS

Tested Kitrun 1976c78 on Darwin arm64 with Claude Code 2.1.351. The build
required removing the duplicate `libc` declaration from the disposable
checkout. The build used the existing lockfile. The launcher recorded native
invocations and then executed the installed Claude binary. The runs used a
disposable home and Git repository, a cleared environment, a synthetic API key,
and a loopback Anthropic response fixture. Each successful print-mode turn
received `fixture reply`. There was no vendor account or managed policy in
the fixture.

| Kitrun selection and native settings | Observation |
| --- | --- |
| Omitted selection, enabled personal hook | The personal `UserPromptSubmit` marker appeared once. |
| `-H marker`, enabled personal hooks | The selected `UserPromptSubmit` marker appeared once. The personal marker count stayed unchanged. |
| `--hooks=`, personal disable omitted | Neither marker appeared. |
| `--hooks=`, personal `disableAllHooks: true` | Neither marker appeared. |
| `-H marker`, personal `disableAllHooks: true` | Preview and launch exited 1 with identical diagnostics naming personal `settings.json`. The native invocation count stayed unchanged. |
| `-H marker`, personal `disableAllHooks: false`, project local `disableAllHooks: true` | Preview and launch exited 1 with identical diagnostics naming project `settings.local.json`. The native invocation count stayed unchanged. |
| `--hooks=`, personal `disableAllHooks: false`, project local `disableAllHooks: true` | Neither marker appeared. |
| `-H marker`, unterminated project-local JSON object | Preview and launch exited 1 with identical parse errors naming project `settings.local.json`. The native invocation count stayed unchanged. |
| `-H marker`, personal string value `"true"` for `disableAllHooks` | Preview accepted the selection. Native launch completed and wrote the selected marker. |

Explicit native arguments after `--` affected the result in the following
cases. The launch preview reports the Kitrun selection.

| Kitrun arguments and fixture state | Observation |
| --- | --- |
| `--hooks= -- --setting-sources user`, enabled personal hook | Claude loaded the personal settings and wrote the personal marker. |
| `--hooks= -- --setting-sources user --settings '{"disableAllHooks":false}'`, personal `disableAllHooks: true` | Claude wrote the personal marker. |
| `-H marker -- --settings '{"disableAllHooks":true}'`, enabled personal settings | Claude completed the turn and wrote neither marker. |
| `-H marker -- --setting-sources user --settings '{"disableAllHooks":false}'`, project local `disableAllHooks: true` | Kitrun rejected both preview and launch before native invocation, naming project `settings.local.json`. |

The candidate rerun on `96f4b78` preserved the boolean outcomes above. Both entry points also rejected the malformed string value before starting Claude. [Candidate results](board-fixes.md)
