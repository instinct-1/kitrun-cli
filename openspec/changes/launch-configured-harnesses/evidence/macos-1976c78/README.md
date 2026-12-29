# macOS integrated candidate checks

Kitrun source commit `1976c789c5ce921f9a7bde24b6ac3a86c0431ad020c685edda602fbc37ba939f`, with one of two identical `libc = "0.2"` entries removed from Cargo.toml locally to allow Cargo to parse the manifest. The locked debug binary SHA-256 was `3f4d367dde52a15718728d7f33824a585abd17b817ee9743233435c4fd9c6e9a`. Tested on macOS 27.3 (26C62) arm64 with Rust 1.99.1 on 2026-12-29.

The [Cargo suite](cargo-test.txt) recorded 13 passing unit tests and 21 passing integration tests. The bundled admin cache integrity test failed while reading the staged path after native exit. Both run retention integration cases and the Grok leader retention unit test passed.

The [recording checks](recording-output.txt) used isolated fixture settings and recording shell executables. For this rerun the shared target uses a Claude-supported provider name, and the child copies its generated config during launch before Kitrun removes the run files. The synthetic credential is checked in the child and omitted from the output.

The [native discovery checks](native-discovery-output.txt) used Codex CLI 0.180.0 app-server with an isolated home and Git repository. They exercised selected skills, default skills, repository collision and exclusion using the repository's OpenSpec skill. These checks require no vendor credentials.

```sh
mise exec -- cargo test --locked
mise exec -- cargo build --locked
ruby openspec/changes/launch-configured-harnesses/evidence/macos-1976c78/recording-checks.rb target/debug/kitrun
ruby openspec/changes/launch-configured-harnesses/evidence/macos-6b59914/native-discovery.rb target/debug/kitrun
```
