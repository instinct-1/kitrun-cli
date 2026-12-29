## Why

Users need a standard installation command and a way to discover a new release without interrupting harness automation.

## What Changes

- Document installation from source and crates.io.
- Offer an update during eligible interactive launches. Add the explicit command `kitrun update`.

## Capabilities

### New Capabilities

- `software-updates` manages release discovery and installation for the Kitrun executable.

## Impact

The CLI reads the public crates.io index and uses Cargo to install a selected version. The package includes the bundled installer skills.
