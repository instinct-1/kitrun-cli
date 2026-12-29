source = File.read(ARGV.fetch(0)).gsub('fixture-a','anthropic')
source.sub!('printf \'%s\\n\' "$CODEX_HOME"', 'cp "$CODEX_HOME/config.toml" "$HOME/recorded-codex-config" || exit 6; printf \'%s\\n\' "$CODEX_HOME"') or abort 'recorder marker absent'
source.sub!("File.join(File.read('harness').strip,'config.toml')", "'recorded-codex-config'") or abort 'config read absent'
print source
