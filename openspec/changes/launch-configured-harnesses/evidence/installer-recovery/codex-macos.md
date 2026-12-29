# Installer recovery on Codex and macOS

Codex CLI 0.180.0 ran the native installers from
`kitrun codex -s profile:kitrun-admin` in a disposable home and repository.
Each trial used the locally built Kitrun binary and the configured fixture
directories.

## Review a pinned GitHub import

A disposable Git URL mapping resolved
`https://github.com/kitrun-test/admin-fixture` to a local Git repository.
After selecting `fixture-one` and membership in `recovery-fixture`, the
installer identified revision `8aac0b2440253814d97cdb81b71114441c21032a`
and the selected path `fixture-one/`. It previewed the shared and Codex
skill files, the executable `scripts/report`, its shell and command, and
the internal symlink `report -> scripts/report`. The preview identified
the final path and exact profile selector. Both final paths were absent
when the installer stopped for approval.

The hook installer separately staged a Codex `SessionStart` hook. Its
preview showed the proposed `hooks.json`, `/usr/bin/true` command, and
absence of scripts or symlinks. The final hook profile remained absent.

## Resume after content publication

The approval turn explicitly simulated interruption by stopping after
content publication and before membership. The installed files, mode
`0755` helper, and internal link matched the approved Git tree. The
recovery record marked publication complete and membership pending.
The skill profile file was still absent.

A fresh Codex session received the record path, verified the installed
tree, and wrote `skill:fixture-one` once to `recovery-fixture.jsonc`.
Kitrun dry runs with `-s skill:fixture-one` and
`-s profile:recovery-fixture` selected the installed Codex variant.
A further fresh retry left the selector count at one. The installed
directory, shared skill and executable retained their inode, mode, and
modification time across retries. The profile file also retained its
inode, mode, and modification time on the second retry.

## Resolve an existing destination

With `replace-fixture.md` present, the instruction installer displayed
the exact old-to-new diff and offered keep, replace after backup, or
install under another name. The original text remained in place while
the installer waited for a decision.

The fixture changed that destination after the preview and then approved
the original diff. The installer detected the changed text, preserved
it, showed the revised diff, and stopped for renewed approval.

In a separate fixture the original had mode `0640`. The approved
replacement loaded only when selected. The backup was stored outside
the configured profile directory with the exact original bytes and mode
`0640`. The reported restore procedure recovered those bytes and mode
in the fixture.

The trial exercised each conflict option in the preview and executed
replacement. It simulated the interruption at a known boundary and
changed one destination between preview and approval. It did not inject
a process kill during a filesystem operation or race an external writer
inside a filesystem operation.
