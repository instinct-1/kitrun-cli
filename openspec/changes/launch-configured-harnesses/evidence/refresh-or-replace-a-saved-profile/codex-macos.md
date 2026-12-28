The resume_resolves_current_profile_and_preserves_other_saved_selections integration
test used a disposable SQLite thread and a recording Codex child. After a successful
adoption it changed the harness defaults and the previously selected hook file.
The next launch generated the edited native hook command and preserved the saved
skill. Deleting the selected hook directory stopped resume. A replacement hook
flag resolved its own definition and retained the saved skill.
