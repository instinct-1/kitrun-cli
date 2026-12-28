Kitrun `17ffb0a`, macOS arm64. The locked Rust suite passed 10 unit and 5 integration tests.

Reproduce with `mise exec -- cargo test --locked --test launch repeatable_selections_preserve_registration_order_and_deduplicate_skills`.

The generated native Stop matcher groups contained the orca and buzzer commands in selection order. This checks the generated definition; the live notification check has its own receipt.
