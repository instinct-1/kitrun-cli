Kitrun `17ffb0a`, macOS arm64. The locked Rust suite passed 10 unit and 5 integration tests.

Reproduce with `mise exec -- cargo test --locked --test launch preview_identifies_native_model_and_missing_mappings_stop_before_helpers`.

The preview identified the alternate TOML file, returned its profile model custom-model, and reported native as the source. An explicit mapping returned remote-id and flag as the source.
