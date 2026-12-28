Kitrun `17ffb0a`, macOS arm64. The locked Rust suite passed 10 unit and 5 integration tests.

Reproduce with `mise exec -- cargo test --locked --test launch preview_identifies_native_model_and_missing_mappings_stop_before_helpers`.

The diagnostic contained the requested missing model and target. The recording helper and harness files were both absent.
