Kitrun `17ffb0a`, macOS arm64. The locked Rust suite passed 10 unit and 5 integration tests.

Reproduce with `mise exec -- cargo test --locked --test launch invalid_selector_and_unsupported_hook_stop_launch`.

The ambiguous bare ui name failed before launch and named the profile:ui alternative.
