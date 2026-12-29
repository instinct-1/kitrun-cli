# Linux integration fixtures

Verified Kitrun source commit `09b76fd24d8b6324c7e35e8a9f38f60317c8a58ccf4cb7c3e388d924d56a70b0` on 2026-12-29 in an isolated OrbStack VM running Ubuntu 24.04.5 LTS, aarch64, kernel 7.3.7-orbstack. The locked debug binary used Rust 1.99.1 and had SHA-256 `5848ec7698244b3311afdc66622ef634ce9f23f5e943df38cf15be7dcdc77e38`. SQLite CLI 3.45.1, Ruby 3.2.3 and Codex 0.180.0 were installed inside the VM.

- The [locked suite](cargo-test.txt) passed 13 unit tests and 24 integration tests. The first run identified that the fresh VM needed `sqlite3` for the history test. The recorded run includes that prerequisite.
- The [recording fixture](recording-output.txt) passed all 11 assertion groups. The [adapter script](adapt-recording.rb) updates the [original Ruby fixture](../macos-6b59914/recording-checks.rb) to use a supported Claude provider identifier and capture the generated Codex configuration while the recording child is running. The recorder handles a synthetic credential.
- The [native Codex fixture](native-discovery-output.txt) passed both `skills/list` assertion groups using an isolated temporary Git repository and home directory. It verified limited selection, restoration of defaults, repository precedence and repository exclusion.

The checks used no signed-in account or live provider. Native discovery made no model turn and exercised no other native harness.

Run from the repository root with the pinned Rust toolchain, SQLite CLI, Ruby, Git and Codex 0.180.0 on PATH.

```sh
evidence=openspec/changes/launch-configured-harnesses/evidence
cargo test --locked
cargo build --locked
recorder=$(mktemp)
ruby "$evidence/linux-09b76fd/adapt-recording.rb" \
  "$evidence/macos-6b59914/recording-checks.rb" > "$recorder"
ruby "$recorder" target/debug/kitrun
rm "$recorder"
ruby "$evidence/macos-6b59914/native-discovery.rb" target/debug/kitrun
```
