Kitrun `17ffb0a`, macOS arm64. The locked Rust suite passed 10 unit and 5 integration tests.

Reproduce with `mise exec -- cargo test --locked --test launch resolution_and_real_launch_agree`.

The recorder observed --no-daemon, --model, and native model as three arguments.
