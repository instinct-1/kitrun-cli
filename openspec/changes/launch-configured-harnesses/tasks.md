# Tasks

## 1. Configuration and preview

- [ ] 1.1 Implement explicit onboarding and directory settings. Run the configuration checks in verification.md.
- [ ] 1.2 Resolve individual skills, profiles, repository copies, and harness variants. Check the selected paths and failure cases in previews.
- [ ] 1.3 Resolve native hooks and instruction profiles. Check repeated flags, unsupported hooks, standing instructions, and registration order.
- [ ] 1.4 Resolve targets, models, and command-backed environment settings. Run the missing-mapping and side-effect-free preview checks.

- [ ] 1.5 Verify path expansion from different working directories, literal helper arguments, target defaults, and failure before launch.

## 2. First live harness

- [ ] 2.1 Launch Codex on macOS. Verify native argument forwarding and credential injection with synthetic credentials.
- [ ] 2.2 Compare a Kitrun Bedrock turn with the working launcher on the same target and model. Narrow the personal skills and complete another turn.
- [ ] 2.3 Verify skill visibility, repository exclusion, a native notification, and a scoped Conventional Commit inside Codex.
- [ ] 2.4 Exercise two concurrent Codex sessions. Compare their hooks, skill listings, and persistent settings before and after exit.

- [ ] 2.5 Implement managed thread lookup and adoption. Verify worktree filtering, saved selections, current profile resolution, and target overrides.
- [ ] 2.6 Preserve completed turns across interruption. Kill Codex during a pending turn and resume through the Kitrun picker.

## 3. Guided installation

- [ ] 3.1 Expose the three installers through kitrun-admin. Check their availability in admin and ordinary sessions.
- [ ] 3.2 Install skills from GitHub, a local directory, and a description. Verify the selected files and profile memberships in fresh sessions.
- [ ] 3.3 Install a native hook and two instruction profiles. Run the notification and instruction activation checks.

## 4. Platform and harness coverage

- [ ] 4.1 Implement Claude launch and resume. Verify setting sources, native hook execution, managed policy, and changed instructions on the same thread.
- [ ] 4.2 Implement Kimi launch and resume. Verify explicit skill roots, repository precedence, native hooks, and model alias resolution.
- [ ] 4.3 Implement Grok launch and resume. Verify native and Claude-compatible discovery, hook counts, and exact session IDs.
- [ ] 4.4 Implement OpenCode launch and resume. Verify private-server isolation and rejection of a missing session ID without session creation.
- [ ] 4.5 Exercise onboarding, admin skills, two concurrent launches, and interrupted resume for each harness on macOS and Linux. Record separate evidence per harness and platform.
- [ ] 4.6 Verify native account sign-in inheritance on a configured test account. Record the direct and Kitrun observations.
- [ ] 4.7 Have an independent verifier run the applicable scenario checks on the candidate build and collect current evidence before archive.
