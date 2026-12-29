# Verification

Run the first live checks in Codex on macOS. Use a disposable home and repository with fixture settings, a personal skills root, and the repository OpenSpec skills. Run the adapter checks on macOS and Linux. Use a native marker hook on each platform.

For each of Claude, Kimi, Grok, and OpenCode, repeat the following shared scenarios with its executable, native ID, and configuration in place of the Codex example: First launch on a configured machine, Two simultaneous sessions, Worktree and directory lookup, Adopt a native conversation, Refresh or replace a saved profile, Switch targets on resume, and Resume after forced interruption. Keep a separate receipt per harness and platform under each scenario evidence directory. In the worktree check, start two different harnesses in the same worktree and verify that each picker lists only its own managed sessions.

An independent verifier records the tested build, harness version, platform, observed outcome, and pass or fail for each scenario. Save sanitized transcripts, file comparisons, or notification captures under the indicated evidence directory. These checks require a Kitrun candidate build. The native Codex experiments in design.md establish adapter feasibility only.

## Acceptance results

The [disposition](evidence/disposition.md) maps all 60 scenarios to observations and gaps. The [pairing matrix](evidence/pairings.md) records both platforms for repeated scenarios and the native launch and installer matrices. These records preserve the original pass criteria below. The [independent verification summary](evidence/independent-verification.md) describes earlier runs.

### Reuse of evidence

A receipt can carry forward when it identifies a tested build, platform and native version, demonstrates the same pass condition, and the files relevant to that condition have no behavioral changes between the tested build and release candidate. A recorder uses no native version. Review with `git diff <tested>..<candidate> -- src assets Cargo.toml Cargo.lock` and the relevant scenario spec. Treat changes to the adapter, shared resolver, launch/staging entry point, native history, dependencies or installed asset as affecting any scenario that uses the changed behavior. Rerun affected observations on the release candidate. The earlier receipt remains useful for comparison. Build ranges and unpinned observations require a pinned rerun for sign-off.

For the review baseline, `6b59914` and `6eb2026` have identical production source, assets and Rust dependencies. Since `17ffb0a`, category discovery and profile expansion changed the resolver, Grok resume changed its current skill metadata, and Grok history gained a native index filter. These changes preclude generic reuse of older content selection and affected Grok resume receipts. Linux selector tests with unpinned intermediate builds establish historical coverage only. Post-review changes to bundled admin source selection, hook policy, target validation and lifecycle require scenario-specific reruns before archive.

A native loopback run can prove the exact endpoint/model, marker, history or isolation conditions it exercises. First launch with ordinary vendor sign-in requires authorized test accounts, and vendor endpoint acceptance requires the actual service. Keep an unavailable service or account pending. Build and suite results alone cannot establish those conditions.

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

### Scenario: Grok overlapping discovery sources

- **Surface:** cli
- **Drive:** Place distinct harmless markers in native Grok and Claude-compatible personal sources. Start kitrun grok -s tutor -H pulse in the fixture repository. Inspect discovery with grok inspect --json in the same effective environment, then exercise the skill and hook in the TUI.
- **Pass:** Only the selected personal skill is exposed. One matching event emits exactly one pulse and no unselected personal marker. Direct Grok retains its baseline.
- **Evidence:** evidence/grok-overlapping-discovery-sources/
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
- **Pass:** Each installed executable opens its native terminal interface in the fixture repository, accepts a prompt, and handles its own native commands. Record platform and harness versions for every run.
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

### Scenario: Two simultaneous sessions

- **Surface:** cli
- **Drive:** Snapshot persistent harness settings. Start tutor/notification-A and AWS/notification-B sessions. List skills and trigger hooks in both. Close A, repeat in B, then compare settings.
- **Pass:** Each session exposes its selected skills and fires only its selected hooks. B still works after A exits. Persistent settings match the snapshot.
- **Evidence:** evidence/two-simultaneous-codex-sessions/
- **Scope:** harness-launch

### Scenario: OpenCode provider isolation

- **Surface:** cli
- **Drive:** Start the ordinary OpenCode service with fixture target A. Launch two Kitrun sessions with different test endpoints, model IDs, skill markers, and native hook profiles. Complete a turn in each, close one, and repeat in the survivor and ordinary service.
- **Pass:** Endpoint receipts identify the expected model and synthetic credential binding for each turn. Skill and hook markers stay local to each launch. The ordinary service still reaches target A.
- **Evidence:** evidence/opencode-provider-isolation/
- **Scope:** harness-launch

## guided-installation: On-demand installer skills

### Scenario: Activate administration skills

- **Surface:** cli
- **Drive:** Launch `kitrun codex -s profile:kitrun-admin` and inspect the native listing. Invoke the skill installer. Compare with a tutor-only launch in a repo without installers.
- **Pass:** The admin session exposes three named installers and prompts for input. The tutor-only session exposes none of them.
- **Evidence:** evidence/activate-administration-skills/
- **Scope:** guided-installation

### Scenario: Use admin skills from each harness

- **Surface:** cli
- **Drive:** In each harness select profile:kitrun-admin. Install a fixture skill, a marker hook using that harness's supported event, and a selectable instruction. Launch again with the new skill, hook, and instruction. Compare a bare launch.
- **Pass:** All three installers ask for input and write to the configured paths. The fresh selected session exercises all three artifacts. Installation alone preserves existing defaults.
- **Evidence:** evidence/use-admin-skills-from-each-harness/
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

## configuration: Native configuration inheritance

### Scenario: First launch on a configured machine

- **Surface:** cli
- **Drive:** In a disposable, signed-in account, run plain `codex` first. Record the model, account identity, skill list, hook marker, and approval preference. Run `kitrun init`, then `kitrun codex`, in the same repository.
- **Pass:** Init reports Codex and its configuration. Both launches complete a turn with the same account and settings. No new sign-in is required. Native configuration files are unchanged.
- **Evidence:** evidence/first-launch-on-a-configured-machine/
- **Scope:** configuration

### Scenario: Unset and empty personal defaults

- **Surface:** cli
- **Drive:** Trigger the same event with the hooks default omitted, then with an explicitly empty hook list. Compare a direct Codex launch and inspect skill and model selections.
- **Pass:** Only the empty-list Kitrun session suppresses the hook. Other categories match their baseline and direct Codex still fires it.
- **Evidence:** evidence/unset-and-empty-personal-defaults/
- **Scope:** configuration

### Scenario: Alternative base configuration

- **Surface:** cli
- **Drive:** Give the ordinary base and a dotfiles base different model defaults. Select the dotfiles base. Preview with and without an explicit model mapping.
- **Pass:** The preview identifies the dotfiles base, the effective model, and the source of any override.
- **Evidence:** evidence/alternative-base-configuration/
- **Scope:** configuration

### Scenario: First launch across four native configurations

- **Surface:** cli
- **Drive:** For each harness, start a direct interactive turn in a disposable configured account. Record nonsecret account and provider identity, model, permission mode, skill and hook markers, and an instruction marker. Run kitrun init and repeat through Kitrun.
- **Pass:** Each harness completes a turn with the same identity, model, permission mode, content, and instructions. Its persistent settings match their pre-init snapshot.
- **Evidence:** evidence/first-launch-across-four-native-configurations/
- **Scope:** configuration

## configuration: Configured paths

### Scenario: Paths independent of the launch directory

- **Surface:** cli
- **Drive:** Set DOTFILES to a directory with spaces. Use `$DOTFILES` for the executable, `${DOTFILES}` for skillsDir, and a relative profilesDir. Preview from two repositories. Repeat with a leading `~/`.
- **Pass:** Both previews resolve identical absolute paths for each configuration. A real launch executes the intended fixture helper.
- **Evidence:** evidence/paths-independent-of-the-launch-directory/
- **Scope:** configuration

### Scenario: Missing path variable

- **Surface:** cli
- **Drive:** Unset DOTFILES, then set it to an empty string. In each case run a launch and preview with `${DOTFILES}/bin/helper` in the command field.
- **Pass:** All four calls exit nonzero, identify DOTFILES and command, and leave both recording executables untouched.
- **Evidence:** evidence/missing-path-variable/
- **Scope:** configuration

## session-content: Selection during migration

### Scenario: Narrow a native session

- **Surface:** cli
- **Drive:** Install tutor and AWS fixtures only in Codex's normal personal skill location. Compare a bare launch, `kitrun codex -s socratic-tutor`, and `kitrun codex -H quiet`. Include a repository skill and a native hook.
- **Pass:** The skill flag removes the personal AWS fixture and retains the repository skill and native hook. The hook flag replaces the native hook and retains the baseline skills. Sign-in, model, and preferences persist.
- **Evidence:** evidence/narrow-a-native-session/
- **Scope:** session-content

### Scenario: Claude customization sources

- **Surface:** cli
- **Drive:** Launch kitrun claude -s tutor -H pulse -i review. Invoke the selected skill, trigger a harmless native hook, and inspect the instruction markers. Repeat with --ignore repo-skills. Compare with a direct launch.
- **Pass:** Only the chosen personal skill and personal hook are active. Exclusion removes the repository skill. Standing and review instructions remain present. Native sign-in and permission settings match the baseline.
- **Evidence:** evidence/claude-customization-sources/
- **Scope:** session-content

### Scenario: Kimi explicit skill directories

- **Surface:** cli
- **Drive:** Create a selected personal skill, a repository-only skill, and two differently marked copies of a same-named skill. Inspect or invoke each after kitrun kimi -s <profile>. Repeat with --ignore repo-skills.
- **Pass:** Kimi can use the selected personal and repository-only skills. The repository copy wins the collision. Exclusion removes the repository-only entry and restores the selected personal copy.
- **Evidence:** evidence/kimi-explicit-skill-directories/
- **Scope:** session-content

## harness-launch: Shared targets and harness defaults

### Scenario: Target defaults per harness

- **Surface:** cli
- **Drive:** Configure two targets and set the first as the Codex default. Give the first target separate Codex and Claude bindings and models. Preview bare Codex, Claude on the first target, and Codex on the second target.
- **Pass:** Each preview resolves the expected target, binding, and exact model ID. Both harnesses on the first target reference the same shared helper.
- **Evidence:** evidence/target-defaults-per-harness/
- **Scope:** harness-launch

### Scenario: Unsupported target for harness

- **Surface:** cli
- **Drive:** Request a Claude-only target from Codex with a recording credential helper.
- **Pass:** The error identifies both names. Neither credentials nor Codex are invoked.
- **Evidence:** evidence/unsupported-target-for-harness/
- **Scope:** harness-launch

### Scenario: Kimi resolves a native model alias

- **Surface:** cli
- **Drive:** Configure two fixture targets with distinct Kimi model aliases, exact IDs, and credential bindings. Launch each with the same Kitrun model name. Compare the preview with the requests received at the two fixture endpoints.
- **Pass:** Each call reaches its configured provider with the expected ID and synthetic identity. A bare Kimi session retains its original default.
- **Evidence:** evidence/kimi-resolves-a-native-model-alias/
- **Scope:** harness-launch

## harness-launch: Credential helper invocation

### Scenario: Literal arguments and helper failure

- **Surface:** cli
- **Drive:** Use a helper with a literal argument containing spaces and a dollar sign. Return a synthetic token with a newline. Repeat with a nonzero helper exit and exactly the same argv.
- **Pass:** The child receives the exact token on success. On failure Kitrun reports the helper and variable and starts no harness.
- **Evidence:** evidence/literal-arguments-and-helper-failure/
- **Scope:** harness-launch

## harness-launch: Resume picker and adoption

### Scenario: Worktree and directory lookup

- **Surface:** cli
- **Drive:** Start two managed threads in one worktree, one in a sibling worktree, and one outside Git. Open the picker from a subdirectory of the first worktree, the outside directory, and an unused directory.
- **Pass:** The first list has the two matching entries in descending activity order with title, activity, and target. The outside directory has one. The unused directory reports no matches and exits.
- **Evidence:** evidence/worktree-and-directory-lookup/
- **Scope:** harness-launch

### Scenario: Adopt a native conversation

- **Surface:** cli
- **Drive:** Create a thread in plain Codex. From another worktree run `kitrun codex --resume <thread-id> -s socratic-tutor`. Check the thread context and reopen both pickers.
- **Pass:** The original thread continues with the tutor selection. Only its original worktree lists it as managed.
- **Evidence:** evidence/adopt-a-native-conversation/
- **Scope:** harness-launch

### Scenario: Exact native identity

- **Surface:** cli
- **Drive:** Create two similarly titled native conversations. Resume the older one by ID. Repeat with an unused well-formed ID and with an ID known only to another harness. Compare the native session lists before and after.
- **Pass:** The older conversation retains its identity. Both invalid lookups fail without adding a native session or Kitrun entry.
- **Evidence:** evidence/exact-native-identity/
- **Scope:** harness-launch

## harness-launch: Resume selections

### Scenario: Refresh or replace a saved profile

- **Surface:** cli
- **Drive:** Edit an adopted thread's hook profile and resume. Remove it and retry. Then resume with `-H buzzer`. Change unrelated harness defaults between runs.
- **Pass:** The updated hook runs on the first resume. The missing profile stops the second. The third keeps the thread and other saved selections and runs only the replacement hook.
- **Evidence:** evidence/refresh-or-replace-a-saved-profile/
- **Scope:** harness-launch

### Scenario: Switch targets on resume

- **Surface:** cli
- **Drive:** Resume on a target that maps the saved model name to a different ID. Try another target without that mapping. Retry with `--model` set to an available name.
- **Pass:** The first uses the new exact ID. The second lists the available model names before launch. The third resumes the same thread with the requested model.
- **Evidence:** evidence/switch-targets-on-resume/
- **Scope:** harness-launch

### Scenario: Claude refreshes instructions on resume

- **Surface:** cli
- **Drive:** Complete a marked turn in Claude with an instruction profile containing OLD. Change the profile to NEW. Resume that exact session through Kitrun and inspect the effective instructions for a fresh turn.
- **Pass:** The native session ID and completed turn persist. The effective instruction for the fresh turn contains NEW. Historical context may still mention OLD.
- **Evidence:** evidence/claude-refreshes-instructions-on-resume/
- **Scope:** harness-launch

## harness-launch: Interrupted conversation history

### Scenario: Resume after forced interruption

- **Surface:** cli
- **Drive:** Complete a turn with a unique marker and known reply. Block the next provider response, forcibly terminate Codex, then use `kitrun codex --resume` and submit a fresh turn.
- **Pass:** The picker finds the original thread. The fresh turn includes the completed marker and reply, uses the current selected skills, and receives a response.
- **Evidence:** evidence/resume-after-forced-interruption/
- **Scope:** harness-launch

## session-content: Categorized skill discovery

### Scenario: Select skills by category and prefix

- **Surface:** cli
- **Drive:** Preview all three category patterns. Select a nested skill by short name. Launch with a profile that contains overlapping patterns.
- **Pass:** Each pattern selects skills at its specified depth. Overlapping results appear once. Resources and variants do not appear as separate skills.
- **Evidence:** evidence/categorized-skills/
- **Scope:** session-content

### Scenario: Resolve conflicting or empty selections

- **Surface:** cli
- **Drive:** Select a duplicate short name, two conflicting paths, and an unmatched pattern.
- **Pass:** Each launch stops. The diagnostic identifies the conflicting paths or the unmatched pattern.
- **Evidence:** evidence/categorized-skills/
- **Scope:** session-content

### Scenario: Match profiles across category depths

- **Surface:** cli
- **Drive:** Select skill, hook, and instruction profiles using aws/**/rds*. Include matches at three depths and other names. Repeat a selection already in standing instructions.
- **Pass:** The preview and generated native configuration contain the expected matches once. An unsupported hook stops the launch.
- **Evidence:** evidence/categorized-skills/
- **Scope:** session-content

## guided-installation: Installer source review

### Scenario: Review a pinned GitHub import

- **Surface:** cli
- **Drive:** Select a GitHub fixture skill containing an executable and an internal symlink. Inspect the approval screen and the destination before approving.
- **Pass:** The preview identifies the URL, full commit, selected path, changes, scripts, link targets, and dependencies. Publication waits for approval and uses the reviewed revision.
- **Evidence:** evidence/installer-recovery/codex-macos.md
- **Scope:** guided-installation

## guided-installation: Installer conflicts and recovery

### Scenario: Resolve an existing destination

- **Surface:** cli
- **Drive:** Stage a differing instruction over an existing file, inspect the options, and approve replacement in a separate run. Restore the backup.
- **Pass:** The diff and keep, rename, and replace choices appear. The replacement preserves a backup with the original bytes and mode.
- **Evidence:** evidence/installer-recovery/codex-macos.md
- **Scope:** guided-installation

## guided-installation: Installer conflicts and recovery

### Scenario: Resume after content publication

- **Surface:** cli
- **Drive:** Stop between publishing approved content and applying its profile entry. Retry twice. Repeat with a conflicting concurrent edit.
- **Pass:** Retry verifies the installed content and adds the pending entry once. Content is unchanged on retry. A conflicting edit is preserved pending renewed approval.
- **Evidence:** evidence/installer-recovery/codex-macos.md
- **Scope:** guided-installation

## harness-launch: Run file retention

### Scenario: Dispose of a private launch

- **Surface:** cli
- **Drive:** Exercise preparation and spawn failures and a normal native exit. Check the managed run files and the original native session and archive paths.
- **Pass:** Kitrun removes the disposable files after all tracked users release their run. Native history remains accessible at its original paths.
- **Evidence:** evidence/run-file-retention.md
- **Scope:** harness-launch

## harness-launch: Run file retention

### Scenario: Recover an abandoned run

- **Surface:** cli
- **Drive:** Interrupt the launcher, relaunch while its child is active, then relaunch again after the child exits. Repeat with a Grok leader socket present.
- **Pass:** The active child and Grok socket defer cleanup. A later launch removes the disposable files after release.
- **Evidence:** evidence/run-file-retention.md
- **Scope:** harness-launch

## configuration: Separate content locations

### Scenario: Unknown setting

- **Surface:** CLI on a disposable configuration.
- **Drive:** Misspell a top-level, harness, or target field. Run preview and launch.
- **Pass:** Both commands identify the field and settings file and stop before invoking the harness.
- **Evidence:** [Regression results](evidence/board-fixes.md)
- **Scope:** configuration

## session-content: Native hook selection

### Scenario: Claude hook disablement

- **Surface:** Claude on a disposable account with native marker hooks.
- **Drive:** Enable a native marker and a selected marker separately. Set `disableAllHooks` to true. Try empty and nonempty selections in preview and launch.
- **Pass:** Empty selection preserves disablement. A nonempty selection reports the conflicting source before startup.
- **Evidence:** [Native marker checks](evidence/claude-hook-disable-macos.md) and [candidate rerun](evidence/board-fixes.md)
- **Scope:** session-content

## harness-launch: Resume selections

### Scenario: Reset a saved selection

- **Surface:** Managed Codex thread with fixture defaults.
- **Drive:** Save a personal selection and exclude repository skills. Change defaults. Reset skills, hooks, and repository inclusion. Resume again after changing defaults.
- **Pass:** Cleared categories follow current defaults across resumes. Repository skills return. Explicit flags take precedence.
- **Evidence:** [Regression results](evidence/board-fixes.md)
- **Scope:** harness-launch

## guided-installation: Discovery and selector impact

### Scenario: Pause with a broad selector and install a duplicate leaf name

- **Surface:** cli and guided installer
- **Drive:** In a disposable configuration, select broad skill, hook and instruction patterns and configure bare defaults and a saved skill profile. Pause each installer with valid staged content, then propose a new matching entry and separately a duplicate leaf in another category.
- **Pass:** Live previews stay unchanged during the pause. Before publication, the installer shows changed pattern membership and each affected ambiguous selector, and offers qualification or renaming. After an approved safe publication, bare and explicit previews resolve as reviewed.
- **Evidence:** Record native installer transcripts and before/after previews. Automated fixture coverage of resolver behavior alone does not prove the guided conversation.

### Scenario: Activate a default hook

- **Surface:** guided installer
- **Drive:** In a disposable configuration with inherited personal hooks and no harness hook setting, request a default hook; inspect the proposed setting and effect before approval, then activate and preview.
- **Pass:** The installer explains replacement of inherited personal hooks, obtains approval for the complete list, and the bare preview reflects it.
- **Evidence:** Record a native installer transcript and before/after previews.

## Code review recheck

The recheck records per-finding fixes, native observations, negative controls and remaining acceptance scope. The code review has a narrower scope than acceptance task 4.7. [Board dispositions](../../../docs/reviews/2026-12-29-kitrun-code-recheck.md)
