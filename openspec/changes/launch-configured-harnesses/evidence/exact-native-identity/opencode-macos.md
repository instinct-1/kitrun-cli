macOS arm64, OpenCode 2.6.7, Kitrun 17ffb0a.

The native SQLite session_v2 table had 10 rows before and after requesting a well-formed unused session ID. Kitrun returned a nonzero exit with No accessible opencode conversation. The integrated first and resumed turns in the same fixture used an existing exact ID.
