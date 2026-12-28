# Verification

Run the first live checks in Codex on macOS. Use a disposable home and repository with fixture settings, a personal skills root, and the repository OpenSpec skills. For the platform matrix, repeat on Linux with a platform-appropriate hook.

An independent verifier records the tested build, harness version, platform, observed outcome, and pass or fail for each scenario. Save sanitized transcripts, file comparisons, or notification captures under the indicated evidence directory. These are planned checks. No live evidence exists yet.

## configuration: Explicit onboarding

### Scenario: Unconfigured launch

- **Surface:** cli
- **Drive:** In a clean test account, run `kitrun codex` with a recording Codex executable on PATH.
- **Pass:** The message names `kitrun init`. The process exits nonzero and the recording executable receives no call.
- **Evidence:** evidence/unconfigured-launch/
- **Scope:** configuration

## configuration: Separate content locations

### Scenario: Default directories

- **Surface:** cli
- **Drive:** Run `kitrun init` in a fresh test account. Accept defaults and inspect the file and directories.
- **Pass:** Both configured paths and the three profile subdirectories exist.
- **Evidence:** evidence/default-directories/
- **Scope:** configuration

### Scenario: Dotfiles checkout

- **Surface:** cli
- **Drive:** Run `kitrun init --profiles-dir <checkout>/ai/kitrun-profiles`. Set skillsDir to <checkout>/ai/shared/skills and add a JSONC comment. Preview a fixture profile.
- **Pass:** The settings parse and the preview identifies the selected skill under the checkout's skills root.
- **Evidence:** evidence/dotfiles-checkout/
- **Scope:** configuration

## configuration: Harness defaults

### Scenario: Default launch

- **Surface:** cli
- **Drive:** Give Codex and Claude distinct defaults. Run `kitrun codex --dry-run`, then launch `kitrun codex`.
- **Pass:** The preview selects the Codex defaults. The running harness receives that configuration.
- **Evidence:** evidence/default-launch/
- **Scope:** configuration

## session-content: Skill selection

### Scenario: Limited selection

- **Surface:** cli
- **Drive:** With an AWS skill in the default profile and this repo's OpenSpec skills, run `kitrun codex -s socratic-tutor`. Inspect the native skill listing. Repeat with a bare launch.
- **Pass:** The selected launch exposes the tutor and OpenSpec skills without the AWS skill. The bare launch restores the AWS default.
- **Evidence:** evidence/limited-selection/
- **Scope:** session-content

### Scenario: Overlapping profiles

- **Surface:** cli
- **Drive:** Run `kitrun codex -s profile:ui,profile:accessibility --skills skill:impeccable --dry-run` with impeccable in both profiles and a distinct skill in each.
- **Pass:** All three skills appear once.
- **Evidence:** evidence/overlapping-profiles/
- **Scope:** session-content

### Scenario: Ambiguous selector

- **Surface:** cli
- **Drive:** Create a skill and a profile called ui with different contents. Preview `-s ui`, `-s skill:ui`, and `-s profile:ui`.
- **Pass:** The bare selector fails before launch and lists both alternatives. Each qualified selector resolves the indicated content.
- **Evidence:** evidence/ambiguous-selector/
- **Scope:** session-content

## session-content: Repository precedence

### Scenario: Repository collision and exclusion

- **Surface:** cli
- **Drive:** Give both copies distinct skill descriptions. Inspect Codex's skill list with `-s socratic-tutor`, then add `--ignore repo-skills`. Compare both previews.
- **Pass:** The descriptions switch from repository to personal. Repository-only OpenSpec skills disappear in the second session. The first preview identifies the winning and shadowed paths.
- **Evidence:** evidence/repository-collision-and-exclusion/
- **Scope:** session-content

## session-content: Complete harness variants

### Scenario: Shared and specialized copies

- **Surface:** cli
- **Drive:** Place distinct markers in the shared and Codex skill files. Add a helper only to the root. Inspect the selected skill and its resources in Codex and Kimi.
- **Pass:** Codex exposes the variant and no inherited root helper. Kimi exposes the shared copy and helper.
- **Evidence:** evidence/shared-and-specialized-copies/
- **Scope:** session-content

### Scenario: Broken override

- **Surface:** cli
- **Drive:** Remove SKILL.md from the fixture variant, keep the shared copy intact, and run `kitrun codex -s skill:impeccable`.
- **Pass:** Exit is nonzero and the diagnostic identifies the Codex variant. No harness starts.
- **Evidence:** evidence/broken-override/
- **Scope:** session-content

## session-content: Native hook selection

### Scenario: Multiple registrations

- **Surface:** cli
- **Drive:** On macOS, select `-H orca,logi-m4-buzzer`. Configure distinguishable notifications for the same Codex event. Trigger it in Codex. Repeat using two -H flags.
- **Pass:** Both registrations appear in selection order and both notifications appear. The default-only hook does not fire.
- **Evidence:** evidence/multiple-registrations/
- **Scope:** session-content

### Scenario: Unsupported hook

- **Surface:** cli
- **Drive:** Give buzzer only a claude directory. Run `kitrun codex -H buzzer` and repeat with `--dry-run`.
- **Pass:** Both commands fail and identify buzzer and codex. Neither starts Codex.
- **Evidence:** evidence/unsupported-hook/
- **Scope:** session-content

## session-content: Standing and optional instructions

### Scenario: Conventional Commit

- **Surface:** cli
- **Drive:** In a disposable repo, run `kitrun codex`. Ask Codex to edit a file and commit it without mentioning a message convention. Read the resulting subject.
- **Pass:** The subject contains a conventional type, a scope, and a description.
- **Evidence:** evidence/conventional-commit/
- **Scope:** session-content

### Scenario: Additional instruction profiles

- **Surface:** cli
- **Drive:** Use identifiable fixture text. Preview and launch `kitrun codex -i review,terse --instructions accessibility`. Inspect the instructions supplied to Codex.
- **Pass:** All four instruction texts are present, including the standing text.
- **Evidence:** evidence/additional-instruction-profiles/
- **Scope:** session-content

## harness-launch: Supported launches

### Scenario: Native harness matrix

- **Surface:** cli
- **Drive:** First run `kitrun codex` on macOS. Then launch each of codex, claude, kimi, grok, and opencode on each platform from a fixture repo with aliases disabled.
- **Pass:** Each native harness opens the fixture repository and accepts a prompt. Record platform and harness versions for every run.
- **Evidence:** evidence/native-harness-matrix/
- **Scope:** harness-launch

## harness-launch: Target and model selection

### Scenario: Target switch

- **Surface:** cli
- **Drive:** Configure br-runtime-us, br-runtime-global, and a Mantle target with distinct mappings for sol. Launch with each target, `--model sol`, and identical content flags. Inspect the effective connection.
- **Pass:** Each launch uses its configured endpoint or provider and exact model ID. The content selection is identical.
- **Evidence:** evidence/target-switch/
- **Scope:** harness-launch

### Scenario: Missing model mapping

- **Surface:** cli
- **Drive:** Use a recording credential helper and a model absent from the target. Run `kitrun codex --target br-runtime-us --model missing`.
- **Pass:** The command fails, names missing and br-runtime-us, and calls neither the helper nor the harness.
- **Evidence:** evidence/missing-model-mapping/
- **Scope:** harness-launch

## harness-launch: Command-backed credentials

### Scenario: Credential injection

- **Surface:** cli
- **Drive:** Use a test helper that returns a synthetic token. Launch with a recording executable that checks the variable and emits only a match result.
- **Pass:** The child reports a match. User-facing logs and recorded evidence contain no token.
- **Evidence:** evidence/credential-injection/
- **Scope:** harness-launch

## harness-launch: Launch preview

### Scenario: Side-effect-free preview

- **Surface:** cli
- **Drive:** Use wrappers that record every helper or harness invocation. Run `kitrun codex --dry-run` with valid defaults.
- **Pass:** The listed configuration matches the fixtures. Neither wrapper records a call. The preview shows no credential value.
- **Evidence:** evidence/side-effect-free-preview/
- **Scope:** harness-launch

## harness-launch: Argument boundary

### Scenario: Native flags and quoting

- **Surface:** cli
- **Drive:** Check `kitrun codex -h`. Capture child arguments from `kitrun codex -- --model native-id 'two words'`.
- **Pass:** Help describes Codex launch options. The forwarded arguments retain their order and the final argument remains one string.
- **Evidence:** evidence/native-flags-and-quoting/
- **Scope:** harness-launch

## harness-launch: Concurrent session isolation

### Scenario: Two simultaneous Codex sessions

- **Surface:** cli
- **Drive:** Snapshot persistent harness settings. Start tutor/notification-A and AWS/notification-B sessions. List skills and trigger hooks in both. Close A, repeat in B, then compare settings.
- **Pass:** Each session exposes its selected skills and fires only its selected hooks. B still works after A exits. Persistent settings match the snapshot.
- **Evidence:** evidence/two-simultaneous-codex-sessions/
- **Scope:** harness-launch

## guided-installation: On-demand installer skills

### Scenario: Activate administration skills

- **Surface:** cli
- **Drive:** Launch `kitrun codex -s profile:kitrun-admin` and inspect the native listing. Invoke the skill installer. Compare with a tutor-only launch in a repo without installers.
- **Pass:** The admin session exposes three named installers and prompts for input. The tutor-only session exposes none of them.
- **Evidence:** evidence/activate-administration-skills/
- **Scope:** guided-installation

## guided-installation: Skill installation

### Scenario: Choose from GitHub

- **Surface:** cli
- **Drive:** Supply a GitHub fixture with two skills and a Codex variant. Choose one, decline profile membership, then launch a fresh Codex with `-s skill:<name>`. Inspect a bare launch too.
- **Pass:** Only the chosen skill is installed. The fresh selected session loads its Codex variant. Existing default profiles are unchanged.
- **Evidence:** evidence/choose-from-github/
- **Scope:** guided-installation

### Scenario: Import or create locally

- **Surface:** cli
- **Drive:** Import a fixture skill from disk. In a second run, describe a new skill and choose an existing profile for it. Launch Codex with that profile.
- **Pass:** The imported files are present. The created skill has SKILL.md and appears in the selected profile in a fresh session.
- **Evidence:** evidence/import-or-create-locally/
- **Scope:** guided-installation

## guided-installation: Hook installation

### Scenario: Install a notification hook

- **Surface:** cli
- **Drive:** Use the hook installer on macOS. Specify Codex, a documented event, and a recognizable notification message. Launch with `-H <profile>` and trigger the event.
- **Pass:** The profile contains the Codex setup and the requested notification appears in the live check.
- **Evidence:** evidence/install-a-notification-hook/
- **Scope:** guided-installation

## guided-installation: Instruction installation

### Scenario: Choose instruction activation

- **Surface:** cli
- **Drive:** Import existing text as standing. Draft another instruction as selectable. Compare a bare Codex session with `kitrun codex -i <selectable-name>`.
- **Pass:** The bare session receives only the standing fixture. The explicit launch receives both.
- **Evidence:** evidence/choose-instruction-activation/
- **Scope:** guided-installation
