require 'socket'
require 'timeout'
require 'json'
require 'fileutils'
require 'tmpdir'
require 'digest'
require 'securerandom'
root=Dir.mktmpdir("kitmac-")
puts root
STDOUT.flush
h=ARGV.fetch(0)
kit=ARGV.fetch(1)
home="#{root}/home"
repo="#{root}/repo"
cfg="#{home}/.config"
kcfg="#{cfg}/kitrun"
state="#{root}/state"
[home,repo,kcfg,state].each { |d| FileUtils.mkdir_p d }
system('/usr/bin/git','init','-q',repo)
server=TCPServer.new('127.0.0.1',0)
url="http://127.0.0.1:#{server.addr[1]}"
def write(p,s)
  FileUtils.mkdir_p(File.dirname(p))
  File.write(p,s)
end
common={'HOME'=>home,'XDG_CONFIG_HOME'=>cfg,'XDG_STATE_HOME'=>state,'XDG_DATA_HOME'=>"#{root}/data",'XDG_CACHE_HOME'=>"#{root}/cache",'PATH'=>ENV.fetch('PATH'),'TERM'=>'xterm-256color','ANTHROPIC_BASE_URL'=>url,'ANTHROPIC_AUTH_TOKEN'=>'fixture','CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC'=>'1','DISABLE_AUTOUPDATER'=>'1','FIXTURE_TOKEN'=>'fixture','GROK_DISABLE_TELEMETRY'=>'1','DO_NOT_TRACK'=>'1'}
models={'claude'=>'claude-sonnet-4-6','grok'=>'claude-sonnet-4-6','kimi'=>'exact-id','opencode'=>'exact-id'}
model=models.fetch(h)
binding={defaultModel:'exact',models:{exact:model}}
if %w[kimi opencode grok].include?(h)
  binding[:env]={FIXTURE_TOKEN:{helper:'fixture'}}
end
write("#{kcfg}/settings.jsonc",JSON.pretty_generate({skillsDir:'skills',profilesDir:'profiles',credentialHelpers:{fixture:{command:'/bin/echo',args:['fixture']}}, targets:{fixture:{provider:(h=='claude' ? 'anthropic' : 'fixture'),harnesses:{h=>binding}}}}))
write("#{home}/.grok/config.toml",%Q{[model_providers.fixture]\nbase_url = "#{url}/v1"\napi_backend = "messages"\nenv_key = "FIXTURE_TOKEN"\ndefault_model = "old"\ntelemetry = false\n})
write("#{home}/.kimi-code/config.toml",%Q{[providers.fixture]\ntype = "openai"\nbase_url = "#{url}/v1"\napi_key_env = "FIXTURE_TOKEN"\n[models.old]\nprovider = "fixture"\nmodel = "old-id"\nmax_context_size = 8192\n[loop_control]\nmax_attempts_per_step = 1\n})
write("#{cfg}/opencode/opencode.json",JSON.generate({providers:{fixture:{package:'@opencode/ai/providers/openai-compatible',env:['FIXTURE_TOKEN'],settings:{baseURL:"#{url}/v1"},models:{'exact-id'=>{name:'Exact Model'}}}}}))
write("#{home}/.claude/settings.json","{}")
%w[alpha beta].each do |s|
  write("#{kcfg}/skills/#{s}/SKILL.md","---\nname: #{s}\ndescription: SKILL_#{s.upcase}_MAC\n---\n#{s}\n")
  dir="#{kcfg}/profiles/hooks/#{s}/#{h}"
  command="printf #{s} >> \"$TEST_MARKER\""
  case h
  when 'claude','grok'
    write("#{dir}/hooks.json",JSON.generate({hooks:{UserPromptSubmit:[{hooks:[{type:'command',command:command}]}]}}))
  when 'kimi'
    write("#{dir}/hooks.toml","[[hooks]]\nevent = \"UserPromptSubmit\"\ncommand = #{command.to_json}\n")
  when 'opencode'
    write("#{dir}/plugins/start.js",<<~JS)
      export default {id:"kitrun-#{s}",async setup(ctx) {
        const hook = await ctx.session.hook("model.request", async () => {
          await Bun.write(process.env.TEST_MARKER,"#{s}");
        });
        return () => hook.dispose();
      }};
    JS
  end
end
lock=Mutex.new
seen=[]
Thread.new do
  loop do
    Thread.new(server.accept) do |io|
      begin
        request=io.gets.to_s.strip
        headers={}
        while (line=io.gets) && line!="\r\n"
          k,v=line.split(':',2)
          headers[k.downcase]=v.strip if v
        end
        data=io.read(headers.fetch('content-length',0).to_i)
        body=JSON.parse(data.empty? ? '{}' : data)
        raw=JSON.generate(body)
        input=body.fetch('messages',[]).select{|x| x['role']=='user'}.to_json
        File.open("#{root}/shapes","a"){|f| f.puts JSON.dump({marker_any:raw.scan(/MAC_[A-Z_]+/).uniq, role:body.fetch("messages",[]).map{|x| x["role"]}, path:request})}
        marker=input.scan(/MAC_(?:FIRST|BLOCK|AFTER|CONC_A|CONC_B|SURVIVOR)/).last
        reply="MAC_REPLY_#{marker || 'OTHER'}"
        row={marker:marker,alpha:raw.include?('SKILL_ALPHA_MAC'),beta:raw.include?('SKILL_BETA_MAC'),prior:raw.include?('MAC_REPLY_MAC_FIRST'),prior_b:raw.include?('MAC_REPLY_MAC_CONC_B'),first:raw.include?('MAC_FIRST'),model:body['model']}
        if marker
          lock.synchronize { seen << row; File.open("#{root}/summary",'a'){|f|f.puts row.to_json} }
        end
        if marker=='MAC_BLOCK'
          sleep 8
        elsif marker=='MAC_CONC_A'
          deadline=Time.now+12
          sleep 0.05 until lock.synchronize { seen.any?{|row| row[:marker]=='MAC_CONC_B' && row[:beta]} } || Time.now>deadline
        elsif marker=='MAC_CONC_B'
          deadline=Time.now+20
          sleep 0.05 until File.exist?("#{root}/a-exited") || Time.now>deadline
        end
        if request.include?('/messages')
          events=[['message_start',{message:{id:"msg_#{SecureRandom.hex(5)}",type:'message',role:'assistant',content:[],model:model,stop_reason:nil,stop_sequence:nil,usage:{input_tokens:3,output_tokens:1}}}],['content_block_start',{index:0,content_block:{type:'text',text:''}}],['content_block_delta',{index:0,delta:{type:'text_delta',text:reply}}],['content_block_stop',{index:0}],['message_delta',{delta:{stop_reason:'end_turn',stop_sequence:nil},usage:{output_tokens:2}}],['message_stop',{}]]
          out=events.map{|type,d| "event: #{type}\ndata: #{JSON.generate(d.merge(type:type))}\n\n"}.join
        elsif request.include?('/chat/completions')
          obj={id:"fake-#{SecureRandom.hex(5)}",object:'chat.completion.chunk',created:1,model:model}
          chunks=[{delta:{role:'assistant',content:reply},finish_reason:nil},{delta:{},finish_reason:'stop'}]
          out=chunks.map{|item| "data: #{JSON.dump(obj.merge(choices:[item.merge(index:0)]))}\n\n"}.join+"data: [DONE]\n\n"
        else
          out='{}'
        end
        io.write "HTTP/1.1 200 OK\r\nContent-Type: #{out=='{}' ? 'application/json' : 'text/event-stream'}\r\nContent-Length: #{out.bytesize}\r\nConnection: close\r\n\r\n#{out}"
      rescue StandardError => e
        warn "#{h}: #{e.class}"
      ensure
        io.close
      end
    end
  end
end
def start(common,kit,h,root,repo,tag,selection,id=nil)
  prompt="MAC_#{tag}"
  flags=case h
  when 'claude' then ['-p',prompt,'--output-format','json']
  when 'grok' then ['--single',prompt,'--output-format','json','--no-memory','--disable-web-search']
  when 'kimi' then ['--prompt',prompt]
  when 'opencode' then ['run',prompt]
  end
  args=[kit,h,'--target','fixture','-s',"skill:#{selection}",'-H',selection]
  args+=id=='picker' ? ['--resume'] : ['--resume',id] if id
  reader,writer = IO.pipe if id=='picker'
  writer&.puts('1')
  writer&.close
  pid=Process.spawn(common.merge('TEST_MARKER'=>"#{root}/hook-#{tag}"),*args,'--',*flags,unsetenv_others:true,chdir:repo,out:"#{root}/out-#{tag}",err:[:child,:out],pgroup:true,in:reader || :close)
  reader&.close
  pid
end
def completed(pid,root,tag)
  begin
    _,status=Timeout.timeout(18){ Process.wait2(pid) }
  rescue Timeout::Error
    Process.kill('KILL',-pid) rescue nil
    _,status=Process.wait2(pid)
    puts "#{tag} timed out"
  end
  puts "#{tag} status #{status.exitstatus}"
  puts File.read("#{root}/out-#{tag}").gsub(root,'<fixture>') unless status.success?
  STDOUT.flush
  status.success?
end
snap_paths = Dir.glob("#{home}/**/{settings.json,settings.jsonc,config.toml,opencode.json}",File::FNM_DOTMATCH)
snapshot = -> { snap_paths.map {|p| Digest::SHA256.file(p).hexdigest} }
before = snapshot.call
tag='FIRST'
first=start(common,kit,h,root,repo,tag,'alpha')
exit 2 unless completed(first,root,tag)
records=lambda { Dir.glob("#{state}/kitrun/history/*/*.json").map{|p| JSON.parse(File.read(p))} }
ids=records.call
puts ids.to_json.gsub(root,'<fixture>')
id=ids.last && (ids.last['nativeId'] || ids.last['id'])
exit 3 unless id
wait_for=lambda do |tag|
  deadline=Time.now+10
  sleep 0.05 until lock.synchronize{seen.any?{|x| x[:marker]=="MAC_#{tag}" && (tag == "CONC_B" ? x[:beta] : x[:alpha])}} || Time.now>deadline
  lock.synchronize{seen.any?{|x| x[:marker]=="MAC_#{tag}" && (tag == "CONC_B" ? x[:beta] : x[:alpha])}}
end
blocked=start(common,kit,h,root,repo,'BLOCK','alpha',id)
exit 4 unless wait_for.call('BLOCK')
Process.kill('KILL',-blocked)
_, block_status = Process.wait2(blocked)
puts "BLOCK signal #{block_status.termsig}"
if completed(start(common,kit,h,root,repo,'AFTER','beta','picker'),root,'AFTER')
  puts 'completed interrupted recovery'
end
a=start(common,kit,h,root,repo,'CONC_A','alpha')
exit 5 unless wait_for.call('CONC_A')
ids_before_b=records.call.map{|x| x['id']}
b=start(common,kit,h,root,repo,'CONC_B','beta')
puts "overlapping provider requests: #{wait_for.call('CONC_B')}"
completed(a,root,'CONC_A')
File.write("#{root}/a-exited",'')
completed(b,root,'CONC_B')
id2=records.call.find{|x| !ids_before_b.include?(x['id']) && x.dig('selection','skills')==['skill:beta']} 
puts records.call.to_json.gsub(root,'<fixture>')
if id2
  id2=id2['nativeId'] || id2['id']
  completed(start(common,kit,h,root,repo,'SURVIVOR','beta',id2),root,'SURVIVOR')
end

puts "persistent fixtures identical: #{before == snapshot.call}"
