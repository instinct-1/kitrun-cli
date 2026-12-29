# Tasks

## 1. Configuration and preview

- [x] 1.1 Implement explicit onboarding and directory settings. Run the configuration checks in verification.md.
- [x] 1.2 Resolve individual skills, profiles, repository copies, and harness variants. Check the selected paths and failure cases in previews.
- [x] 1.3 Resolve native hooks and instruction profiles. Check repeated flags, unsupported hooks, standing instructions, and registration order.
- [x] 1.4 Resolve targets, models, and command-backed environment settings. Run the missing-mapping and side-effect-free preview checks.

- [x] 1.5 Verify path expansion from different working directories, literal helper arguments, target defaults, and failure before launch.

## 2. First live harness

- [x] 2.1 Launch Codex on macOS. Verify native argument forwarding and credential injection with synthetic credentials.
- [x] 2.2 Compare a Kitrun Bedrock turn with the working launcher on the same target and model. Narrow the personal skills and complete another turn.
- [x] 2.3 Verify skill visibility, repository exclusion, a native notification, and a scoped Conventional Commit inside Codex.
- [x] 2.4 Exercise two concurrent Codex sessions. Compare their hooks, skill listings, and persistent settings before and after exit.

- [x] 2.5 Implement managed thread lookup and adoption. Verify worktree filtering, saved selections, current profile resolution, and target overrides.
- [x] 2.6 Preserve completed turns across interruption. Kill Codex during a pending turn and resume through the Kitrun picker.

## 3. Guided installation

- [x] 3.1 Expose the three installers through kitrun-admin. Check their availability in admin and ordinary sessions.
- [x] 3.2 Install skills from GitHub, a local directory, and a description. Verify the selected files and profile memberships in fresh sessions.
- [x] 3.3 Install a native hook and two instruction profiles. Run the notification and instruction activation checks.

## 4. Platform and harness coverage

- [x] 4.1 Implement Claude launch and resume. Verify setting sources, native hook execution, managed policy, and changed instructions on the same thread.
- [x] 4.2 Implement Kimi launch and resume. Verify explicit skill roots, repository precedence, native hooks, and model alias resolution.
- [x] 4.3 Implement Grok launch and resume. Verify native and Claude-compatible discovery, hook counts, and exact session IDs.
- [x] 4.4 Implement OpenCode launch and resume. Verify private-server isolation and rejection of a missing session ID without session creation.
- [ ] 4.5 Exercise onboarding, admin skills, two concurrent launches, and interrupted resume for each harness on macOS and Linux. Record separate evidence per harness and platform.
- [ ] 4.6 Verify native account sign-in inheritance on a configured test account. Record the direct and Kitrun observations.
- [ ] 4.7 Have an independent verifier run the applicable scenario checks on the candidate build and collect current evidence before archive.

## 5. Categorized skills

- [x] 5.1 Discover categorized skills, resolve skill path patterns and verify profile expansion, variants, and collisions.
- [x] 5.2 Apply recursive category selection to hooks and instructions. Verify globstar matching across all three content types.

## 6. Design board fixes

- [x] 6.1 Bind the bundled installers to embedded sources. Verify native skill discovery and collision errors.
- [x] 6.2 Preserve Claude hook disablement. Compare preview and launch with positive and negative native markers.
- [x] 6.3 Validate adapter inputs before staging or credential retrieval. Report native argument presence without recording argument values.
- [x] 6.4 Check unknown settings and model precedence. Add per-category reset on resume.
- [x] 6.5 Record adoption and updated selections after a completed turn. Batch native lookups and improve picker input.
- [x] 6.6 Remove released run files. Verify retained transcript paths, pre-spawn failure, and deferred cleanup.
- [x] 6.7 Define and exercise installer review, replacement, and recovery. Update first-use commands.
- [x] 6.8 Record a disposition for each scenario and separate results by platform. Keep unresolved acceptance checks open.

## 7. Code review board fixes

- [x] 7.1 Preserve native Claude settings priority and verify effective project, local and managed hooks.
- [x] 7.2 Preserve Codex configuration paths, hook sources, prompt recall and file-backed credentials across launches.
- [x] 7.3 Resolve native skill identities, compose skill profiles and retain repository-owned Grok sources.
- [x] 7.4 Reconcile interrupted launches and prevent stale selections or overlapping managed conversation writers.
- [x] 7.5 Check installer staging, selector impact and default hook replacement before publication.
