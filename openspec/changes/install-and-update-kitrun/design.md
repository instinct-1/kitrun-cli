## Context

Release archives can live anywhere on PATH. Cargo tracks installations under an installation root. The GitHub repository is private.

## Decisions

Use the public crates.io sparse index as the release source. Compare semantic versions and exclude yanked and prerelease entries. Bound the HTTPS lookup using curl. Cargo verifies package downloads and builds the pinned version with its lockfile.

Use Cargo's installer for a tracked installation. For a standalone executable, build in a temporary directory beside the executable and rename the finished binary into place. Run Cargo outside the caller's project. Report missing prerequisites.

Require interactive standard streams. Suppress automatic checks in agent and CI environments. Propagate a marker to harness children. Support KITRUN_NO_UPDATE_CHECK for other launchers. Record the last attempt in the state directory and lock the timestamp during the decision. A failed automatic update must allow the original launch to continue.

## Trade-offs

Compiling updates requires Cargo and a Rust toolchain. An accepted automatic update applies to the next invocation. An agent with a PTY and no identifying environment can set the explicit opt-out. An unanswered prompt expires after five seconds.
