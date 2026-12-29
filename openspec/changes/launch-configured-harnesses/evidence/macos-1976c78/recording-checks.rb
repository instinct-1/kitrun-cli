require 'tmpdir'
require 'fileutils'
require 'json'
require 'open3'
kitrun = File.realpath(ARGV.fetch(0))
Dir.mktmpdir('kitrun-acceptance') do |home|
  Dir.chdir(home) do
    FileUtils.mkdir_p('bin')
    env = {'HOME'=>home,'PATH'=>"#{home}/bin:/usr/bin:/bin",'DOTFILES'=>"#{home}/dot files"}
    run = ->(*args) { Open3.capture3(env, kitrun, *args, unsetenv_others: true) }
    ok = ->(*args) { out, err, status = run.call(*args); raise [args,err].inspect unless status.success?; out }
    preview = ->(*args) { JSON.parse(ok.call(*args,'--dry-run')) }
    assert = ->(value) { raise 'assertion failed' unless value }
    script = ->(name, body) { File.write("bin/#{name}", "#!/bin/sh\n#{body}"); File.chmod(0700,"bin/#{name}") }
    script.call('codex', %q{printf '%s\n' "$CODEX_HOME" > "$HOME/harness"; printf '%s\n' "$@" > "$HOME/argv"; cp "$CODEX_HOME/config.toml" "$HOME/recorded.toml" || exit 6; if [ "${TEST_TOKEN+x}" ]; then [ "$TEST_TOKEN" = 'synthetic fixture' ] || exit 7; echo matched; fi})
    out, err, status = run.call('codex')
    assert.call(!status.success? && err.include?('kitrun init') && !File.exist?('harness'))
    puts 'unconfigured-launch PASS nonzero; diagnostic names kitrun init; recorder absent'
    ok.call('init')
    conf='.config/kitrun'
    settings = JSON.parse(File.read("#{conf}/settings.jsonc"))
    assert.call([settings.fetch('skillsDir'), *%w[skills hooks instructions].map { |category| File.join(settings.fetch('profilesDir'),category) }].all? { |p| File.directory?(File.expand_path(p,File.realpath(conf))) })
    puts 'default-directories PASS both roots and profiles/{skills,hooks,instructions} exist'
    script.call('helper', %q{printf '%s\n' "$1" >> "$HOME/helper"; [ "$1" = 'a $b' ] || exit 8; [ ! -f "$HOME/helper-fails" ] || exit 9; printf 'synthetic fixture\r\n'})
    FileUtils.mkdir_p('dot files/ai/shared/skills/ui')
    File.write('dot files/ai/shared/skills/ui/SKILL.md',"---\nname: ui\ndescription: fixture ui\n---\n")
    File.rename("#{conf}/settings.jsonc","#{conf}/original.json")
    ok.call('init','--profiles-dir',"#{home}/dot files/ai/kitrun-profiles")
    settings = JSON.parse(File.read("#{conf}/settings.jsonc"))
    settings['skillsDir']='${DOTFILES}/ai/shared/skills'
    settings['credentialHelpers']={'shared'=>{'command'=>"#{home}/bin/helper",'args'=>['a $b']}}
    settings['harnesses']={'codex'=>{'defaultTarget'=>'first'},'claude'=>{'defaultTarget'=>'claude-only'}}
    binding = ->(name,id) { {'defaultModel'=>name,'models'=>{name=>id},'env'=>{'TEST_TOKEN'=>{'helper'=>'shared'}}} }
    settings['targets']={
      'first'=>{'provider'=>'anthropic','harnesses'=>{'codex'=>binding.call('one','codex-first'),'claude'=>binding.call('two','claude-first')}},
      'second'=>{'provider'=>'fixture-b','harnesses'=>{'codex'=>binding.call('other','codex-second')}},
      'claude-only'=>{'harnesses'=>{'claude'=>binding.call('only','claude-only-model')}}
    }
    File.write("#{conf}/settings.jsonc", "// fixture JSONC comment\n"+settings.to_json)
    File.write("#{home}/dot files/ai/kitrun-profiles/skills/dotfiles.jsonc", '["skill:ui"]')
    assert.call(preview.call('codex','-s','profile:dotfiles')['skills'].any? { |s| s['path'].end_with?('/dot files/ai/shared/skills/ui') })
    puts 'dotfiles-checkout PASS custom init profiles root; JSONC comment; selected checkout skill'
    a=preview.call('codex')
    b=preview.call('claude','--target','first')
    c=preview.call('codex','--target','second')
    assert.call([a['target'], a['modelId'], b['target'], b['modelId'], c['target'], c['modelId']]==['first','codex-first','first','claude-first','second','codex-second'])

    assert.call([a,b,c].map { |p| p.values_at("modelName", "provider") } == [["one", "anthropic"], ["two", "anthropic"], ["other", "fixture-b"]])
    assert.call([a,b,c].all? { |p| File.realpath(p.dig("credentials","TEST_TOKEN","command"))==File.realpath("bin/helper") })
    assert.call(!File.exist?('helper') && !File.exist?('harness'))
    puts 'target-defaults-per-harness PASS targets first/first/second; exact IDs codex-first/claude-first/codex-second; helper shared; zero invocations'
    out, err, status = run.call('codex','--target','claude-only')
    assert.call(!status.success? && err.include?('claude-only') && err.include?('codex') && !File.exist?('helper') && !File.exist?('harness'))
    puts 'unsupported-target-for-harness PASS diagnostic names claude-only and codex; zero invocations'
    assert.call(ok.call('codex').include?('matched'))
    assert.call(File.read('recorded.toml').match?(/model\s*=\s*["']codex-first["']/))
    puts 'default-launch recorder PASS matching model and credential in generated Codex configuration and child; native turn pending'
    File.unlink('harness')
    File.write('helper-fails','')
    out, err, status = run.call('codex')

    assert.call(!status.success? && err.include?('/bin/helper') && err.include?('TEST_TOKEN') && !File.exist?('harness'))
    assert.call(File.readlines('helper',chomp: true)==['a $b','a $b'])
    puts 'literal-arguments-and-helper-failure PASS literal argv preserved twice; CRLF stripped; child matched synthetic credential; failure named helper and variable with no second child'
    assert.call(ok.call('codex','-h').include?('--target'))
    File.unlink('helper-fails')
    ok.call('codex','--','--model','native-id','two words')
    assert.call(File.readlines('argv',chomp: true)==['--no-daemon','--model','native-id','two words'])
    puts 'native-flags-and-quoting PASS help describes target; argument boundary preserves order and two words'
    File.unlink('harness')
    skill_root = "#{home}/dot files/ai/shared/skills"
    profile_root = "#{home}/dot files/ai/kitrun-profiles"
    File.write("#{profile_root}/skills/ui.jsonc",'["skill:elsewhere"]')
    FileUtils.mkdir_p("#{skill_root}/elsewhere")
    File.write("#{skill_root}/elsewhere/SKILL.md","---\nname: elsewhere\ndescription: profile target\n---\n")
    out, err, status = run.call('codex','-s','ui','--dry-run')
    assert.call(!status.success? && err.include?('skill:ui') && err.include?('profile:ui') && !File.exist?('harness'))
    assert.call(preview.call('codex','-s','skill:ui')['skills'].map { |item| item['name'] }==['ui'])
    assert.call(preview.call('codex','-s','profile:ui')['skills'].map { |item| item['name'] }==['elsewhere'])
    puts 'ambiguous-selector PASS bare ui fails with both alternatives; qualified selectors resolve their own skill'
    FileUtils.mkdir_p("#{skill_root}/ui/codex")
    out, err, status = run.call('codex','-s','skill:ui')
    assert.call(!status.success? && err.include?('/ui/codex') && !File.exist?('harness'))
    puts 'broken-override PASS actual launch rejects incomplete variant; diagnostic names path; zero child invocations'
    FileUtils.mkdir_p("#{profile_root}/hooks/buzzer/claude")
    File.write("#{profile_root}/hooks/buzzer/claude/hooks.json",'{"hooks":{}}')
    [[],['--dry-run']].each do |flags|
      out, err, status = run.call('codex','-H','buzzer',*flags)
      assert.call(!status.success? && err.include?('codex') && err.include?('buzzer') && !File.exist?('harness'))
    end
    puts 'unsupported-hook PASS explicit Claude-only profile rejected in preview and launch; zero child invocations'
  end
end
