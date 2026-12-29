# Installer selector review fixture

The automated `installer_` integration tests use disposable homes and settings with ordinary nested skill, hook, and instruction entries. They check that staged entries outside live discovery roots do not change broad-pattern or default previews; publication changes pattern membership; duplicate leaf names break each configured bare selector; and a nested skill can make a bare skill-profile name ambiguous. A separate preview check observes native hook inheritance before a setting and the selected hook list after a default is set.

These checks exercise the Kitrun resolver and the proposed staging procedure, not a native installer's conversation, approval, publication, or hook execution. Codex CLI 0.180.0 is installed on the test host; no native interactive installer run was performed for these changes. The guided scenarios in verification.md remain to be exercised with a native harness.
