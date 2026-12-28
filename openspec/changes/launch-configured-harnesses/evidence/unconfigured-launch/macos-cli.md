Kitrun `17ffb0a`, macOS arm64. The locked Rust suite passed 10 unit and 5 integration tests.

Reproduce with `mise exec -- cargo test --locked --test launch explicit_setup_and_bundled_admin`.

The unconfigured launch returned the init diagnostic. Init succeeded once and refused to replace existing settings.
