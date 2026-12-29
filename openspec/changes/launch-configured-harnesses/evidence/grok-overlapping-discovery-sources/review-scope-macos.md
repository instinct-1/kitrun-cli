# Grok hook and skill scope on macOS

Grok 1.0.112 (87734434fd21) ran in an isolated home and Git repository on macOS arm64. The launch directory was a repository subdirectory. A direct Grok trust decision covered that fixture repository. Kitrun copied the resulting native trust store into its private home. The tests inspected hook registrations without executing them.

| Invocation | Native discovery |
| --- | --- |
| Direct `grok inspect --json` | Both Claude and Cursor reported personal, repository root and subdirectory hooks. Grok reported no Codex hook registrations despite fixture files in both scopes. |
| `kitrun grok --hooks= --dry-run` and `kitrun grok --hooks= -- inspect --json`, active Claude hooks in both scopes | Both commands exited 1 with the same conflict diagnostic before native invocation. |
| `kitrun grok --hooks= -- inspect --json`, personal Claude and project Cursor only | Grok marked the personal Claude hook disabled and the project Cursor hooks enabled. Project trust stayed enabled. |
| Same Kitrun launch, user TOML disables Claude hooks and `GROK_CURSOR_HOOKS_ENABLED=off` | Grok reported both vendors disabled at both scopes. It attributed the Claude setting to TOML and the Cursor setting to the environment. |

The native skill fixture configured a relative repository root using `../rel`, an absolute repository root, and `~/personal`. Direct inspection listed all three. `kitrun grok --skills= -- inspect --json` listed both repository skills. `kitrun grok --ignore repo-skills -- inspect --json` listed the personal skill. Passing both flags yielded an empty native list.

A separate native headless fixture completed a turn with `--skills=` against a loopback provider and resumed the returned Grok ID with `--reset skills --ignore repo-skills`. The provider received the prior reply on resume, and the native store contained one session. The CLI integration test checks the exact staged paths for each selection on initial launch and resume, and verifies that their previews succeed. The headless test verifies native resume continuity. The skill listings above come from native inspection on fresh launches.

The provider also observed Grok's original skill listing as historical context on the resumed turn. That request still contained the two repository skill markers from the first turn and lacked the newly inherited personal skill marker. Kitrun's staged path configuration and Grok's restored model context are separate. The current Kitrun skill notice on resume enumerates Kitrun's resolved selections, while the native registry also discovers configured roots.
