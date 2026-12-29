# macOS fixture checks

Kitrun source commit `6b599149094b2770417d6367619650debea289d92a08345c76504175cc9ce559`, locked debug binary SHA-256 `4c2eed72ea3bb370b8918da707108ee0d567263ea48b120c452ccf39c7b5671b`. macOS 27.3 (26C62), arm64, Rust 1.99.1. Verified on 2026-12-29 in isolated temporary homes. Harnesses were recording shell fixtures for the CLI checks and no native version applies to them. The synthetic credential was checked in the child and omitted from the recorded output.

Run from the repository root.

```sh
mise exec -- cargo test --locked
mise exec -- cargo build --locked
ruby openspec/changes/launch-configured-harnesses/evidence/macos-6b59914/recording-checks.rb target/debug/kitrun
```

The [suite output](cargo-test.txt) records 20 passing tests. The [recorder output](recording-output.txt) names each assertion group and its outcome.

The [native discovery output](native-discovery-output.txt) uses Codex 0.180.0 app-server `skills/list` from an isolated Git repository. The fixture copies the repository's openspec-propose skill to exercise actual repository content. No provider requests or credentials are needed for native discovery.

```sh
ruby openspec/changes/launch-configured-harnesses/evidence/macos-6b59914/native-discovery.rb target/debug/kitrun
```
