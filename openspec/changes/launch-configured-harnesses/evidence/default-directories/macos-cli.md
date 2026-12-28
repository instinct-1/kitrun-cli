Kitrun `17ffb0a`, macOS arm64. The locked Rust suite passed 10 unit and 5 integration tests.

Reproduce with `mise exec -- cargo test --locked --test launch explicit_setup_and_bundled_admin`.

The default profile resolved exactly three built-in skill files. The other integration fixtures used the default skills, hooks and instructions directories.
