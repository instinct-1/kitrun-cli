require 'tmpdir'
require 'fileutils'
require 'json'
require 'open3'
require 'timeout'
kitrun = File.realpath(ARGV.fetch(0))
Dir.mktmpdir('kitrun-native-discovery') do |home|
  repo = File.join(home,'repo')
  FileUtils.mkdir_p(repo)
  env = {'HOME'=>home,'PATH'=>ENV.fetch('PATH'),'XDG_DATA_HOME'=>File.join(home,'data'),'XDG_CONFIG_HOME'=>File.join(home,'config')}
  options = {chdir: repo, unsetenv_others: true}
  run = ->(*args) { Open3.capture3(env,kitrun,*args,**options) }
  assert = ->(value) { raise 'assertion failed' unless value }
  assert.call(run.call('init').last.success?)
  assert.call(Open3.capture3(env,'git','init','-q',**options).last.success?)
  config = File.join(home,'.config/kitrun')
  make = ->(root,name,description) do
    path = File.join(root,name)
    FileUtils.mkdir_p(path)
    File.write(File.join(path,'SKILL.md'),"---\nname: #{name.split('/').first}\ndescription: #{description}\n---\nFixture text.\n")
    path
  end
  personal = File.join(config,'skills')
  make.call(personal,'aws-fixture','default AWS fixture')
  make.call(personal,'socratic-tutor','personal tutor fixture')
  make.call(File.join(repo,'.agents/skills'),'socratic-tutor','repository tutor fixture')
  make.call(File.join(repo,'.agents/skills'),'openspec-fixture','OpenSpec fixture')
  source_skills = File.realpath('.agents/skills')
  FileUtils.cp_r(File.join(source_skills,'openspec-propose'),File.join(repo,'.agents/skills'))
  settings = File.join(config,'settings.jsonc')
  value = JSON.parse(File.read(settings))
  value['harnesses'] = {'codex'=>{'skills'=>['skill:aws-fixture']}}
  File.write(settings,value.to_json)
  list = ->(*args) do
    Timeout.timeout(20) do
      Open3.popen3(env,kitrun,'codex',*args,'--','app-server',**options) do |stdin, stdout, stderr, child|
        error = Thread.new { stderr.read }
        stdin.puts JSON.generate(id: 0, method: 'initialize', params: {clientInfo: {name: 'kitrun-verification',version: '1.0'}})
        stdin.puts JSON.generate(method: 'initialized')
        stdin.puts JSON.generate(id: 1, method: 'skills/list',params: {cwds: [repo],forceReload: true})
        reply = stdout.each_line.lazy.map { |line| JSON.parse(line) }.find { |message| message['id'] == 1 }
        stdin.close
        raise 'native server failed' unless child.value.success?
        raise error.value unless reply&.key?('result')
        reply.fetch('result').fetch('data').flat_map { |group| group.fetch('skills') }.select { |skill| skill['enabled'] }
      end
    end
  end
  chosen = list.call('-s','skill:socratic-tutor')
  bare = list.call
  assert.call(chosen.any? { |s| s['name']=='socratic-tutor' } && chosen.any? { |s| s['name']=='openspec-propose' })
  assert.call(chosen.none? { |s| s['name']=='aws-fixture' } && bare.any? { |s| s['name']=='aws-fixture' })
  puts 'limited-selection PASS native skills/list: tutor and openspec-propose selected, AWS absent; bare defaults restore AWS'
  excluded = list.call('-s','skill:socratic-tutor','--ignore','repo-skills')
  assert.call(chosen.select { |s| s['name']=='socratic-tutor' }.map { |s| s['description'] } == ['repository tutor fixture'])
  assert.call(excluded.select { |s| s['name']=='socratic-tutor' }.map { |s| s['description'] } == ['personal tutor fixture'])
  assert.call(excluded.none? { |s| s['name']=='openspec-propose' || s['name']=='openspec-fixture' })
  out,_,status = run.call('codex','-s','skill:socratic-tutor','--dry-run')
  assert.call(status.success?)
  plan=JSON.parse(out)
  assert.call(plan['skills'].any? { |s| s['path'].end_with?('/repo/.agents/skills/socratic-tutor') })
  assert.call(plan['shadowedSkills'].to_json.include?('/.config/kitrun/skills/socratic-tutor'))
  out,_,status = run.call('codex','-s','skill:socratic-tutor','--ignore','repo-skills','--dry-run')
  assert.call(status.success? && JSON.parse(out)['skills'].any? { |s| s['path'].end_with?('/.config/kitrun/skills/socratic-tutor') })
  puts 'repository-collision-and-exclusion PASS repository description wins; exclusion restores personal description and removes OpenSpec; preview reports both paths'
end
