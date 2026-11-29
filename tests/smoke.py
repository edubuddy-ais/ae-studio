"""Standard-library HTTP integration smoke test. Expects a compiled binary."""
import shutil, json, os, pathlib, socket, subprocess, sys, tempfile, time, urllib.request, urllib.error
import wave
binary = pathlib.Path(sys.argv[1]).resolve()
root = pathlib.Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as td:
    vault=pathlib.Path(td)/"vault"; shutil.copytree(root/"knowledge"/"vault",vault)
    with socket.socket() as s:
        s.bind(('127.0.0.1',0)); port=s.getsockname()[1]
    env = dict(os.environ, NEXUS_DATA=td, NEXUS_PORT=str(port), NEXUS_MOCK='1', NEXUS_KNOWLEDGE=str(root/'knowledge'), NEXUS_PROJECT=str(pathlib.Path(td)/'project'), NEXUS_VAULT=str(vault))
    output=subprocess.check_output([binary,'key-create','test'],env=env,text=True)
    key=output.splitlines()[-1]; assert key.startswith('nx_local_') and len(key)==73
    server=subprocess.Popen([binary,'serve'],env=env,cwd=root,stdout=subprocess.DEVNULL)
    def req(path,body=None,token=key):
        headers={'Content-Type':'application/json'}
        if token: headers['Authorization']='Bearer '+token
        r=urllib.request.Request(f'http://127.0.0.1:{port}'+path,headers=headers,data=None if body is None else json.dumps(body).encode())
        try:
            with urllib.request.urlopen(r,timeout=3) as res: return res.status,json.load(res)
        except urllib.error.HTTPError as e: return e.code,json.load(e)
    try:
        for _ in range(50):
            try:
                if req('/health',token=None)[0]==200:break
            except OSError:time.sleep(.1)
        else: raise RuntimeError('Server did not start')
        duplicate = subprocess.run([binary,'serve'], env=dict(env,NEXUS_PORT='0'), capture_output=True, timeout=5)
        assert duplicate.returncode != 0
        assert req('/v1/agents',token=None)[0]==401
        assert req('/v1/agents',token='invalid')[0]==401
        assert req('/v1/providers/check',{'provider':'groq'},token=None)[0]==401
        assert req('/v1/providers/check',{'provider':'groq'})[0]==400
        assert req('/v1/settings/ai',token=None)[0]==401
        code,settings=req('/v1/settings/ai'); assert code==200
        policy=settings['policy']; assert policy['global_daily']>=0
        policy['claude']={'model':'sonnet','effort':'high'}
        policy['codex']={'model':'','effort':'xhigh'}
        policy['caps']['groq']={'daily':0,'monthly':0}
        assert req('/v1/settings/ai',policy)[0]==200
        assert req('/v1/settings/ai')[1]['policy']==policy
        invalid=dict(policy,claude={'model':'--unsafe','effort':'high'})
        assert req('/v1/settings/ai',invalid)[0]==400
        assert len(req('/v1/agents')[1])==24
        assert set(["game-designer","qa-engineer","performance-engineer","level-designer","security-engineer","technical-artist","economy-designer","creative-director","narrative-designer","release-manager"]) <= {a['id'] for a in req('/v1/agents')[1] if a['role']=='specialist'}
        assert any(a['id']=='artist' and a['role']=='specialist' for a in req('/v1/agents')[1])
        assert req('/v1/roblox/status',token=None)[0]==401
        assert req('/v1/roblox/uploads',token=None)[0]==401
        assert req('/v1/artist/plan',{'brief':'Roblox gamepass icon'},token=None)[0]==401
        assert req('/v1/roblox/status')[1]['mock'] is True
        assert any(a['id']=='researcher' and a['role']=='specialist' for a in req('/v1/agents')[1])
        assert req('/v1/research/status',token=None)[0]==401
        assert req('/v1/research/requests',{'query':'Roblox R6 rig reference'},token=None)[0]==401
        assert any(a['id']=='sfx-designer' and a['role']=='specialist' for a in req('/v1/agents')[1])
        assert any(a['id']=='vfx-designer' and a['role']=='specialist' for a in req('/v1/agents')[1])
        assert any(a['id']=='freellmapi-light' and a['role']=='worker' for a in req('/v1/agents')[1])
        assert len(req('/v1/skills')[1])==8
        assert req('/v1/memory/search',{'query':'animation'})[1]
        assert req('/v1/tasks',{'agent':'pc-8-10','prompt':'Test controls','skills':['../escape']})[0]==400
        assert req('/v1/playtests/begin',{'agent':'mobile-8-10','device':'mobile','scenario':'Test controls'})[0]==400
        code,t=req('/v1/tasks',{'agent':'mobile-8-10','prompt':'Test animation controls','skills':['roblox-playtesting']}); assert code==202
        p=f"/v1/tasks/{t['id']}"
        for _ in range(40):
            t=req(p)[1]
            if t['status']=='awaiting_approval':break
            time.sleep(.25)
        else:raise AssertionError(t)
        assert 'MOCK ONLY' in t['result']
        events = [e for e in req('/v1/memory/events')[1] if e['task']==t['id']]
        assert [e['kind'] for e in events]==['handoff','retrieve','academy'],events
        assert json.loads(events[1]['detail'])
        handbook = req('/v1/academy/'+t['agent'])[1]
        assert handbook['text'] and json.loads(events[2]['detail'])['revision'] == handbook['revision']
        assert 'Evidence classification: mock only' in (vault / events[0]['detail']).read_text(encoding='utf-8')
        code,d=req(p+'/decision',{'decision':'approved'});assert code==200 and d['changes_applied'] is False
        assert req(p+'/decision',{'decision':'rejected'})[0]==409
        assert req('/v1/emergency-stop',{})[1]['paused'] is True
        brief={'brief':'Roblox inventory','title':'Inventory milestone','departments':['codex'],'qa':'none'}
        assert req('/v1/studio/missions',brief,token=None)[0]==401
        assert req('/v1/studio/missions/preview',brief,token=None)[0]==401
        assert req('/v1/studio/missions/preview',dict(brief,due_utc='2030-02-30 09:00'))[0]==400
        code,preview=req('/v1/studio/missions/preview',brief)
        assert code==200 and [turn['agent'] for turn in preview['turns']]==['codex','codex']
        assert not req('/v1/studio/missions')[1]
        approved_draft=dict(brief,preview_hash=preview['preview_hash'])
        assert req('/v1/studio/missions',dict(approved_draft,brief='Changed scope'))[0]==409
        code,mission=req('/v1/studio/missions',approved_draft)
        assert code==202 and len(mission['tasks'])==2
        assert req('/v1/studio/missions',approved_draft)[0]==409
        mid=mission['workflow']; mp=f'/v1/studio/missions/{mid}'
        assert req('/v1/studio/missions')[1][0]['title']=='Inventory milestone'
        ms=req(mp)[1]; assert ms['state']=='planning' and not ms['plan_ready']
        assert req(mp+'/decision',{'phase':'plan','decision':'approve','snapshot_hash':'wrong'})[0]==409
        assert req('/v1/queue/pause',{'paused':False})[0]==200
        for _ in range(60):
            ms=req(mp)[1]
            if ms['plan_ready']:break
            time.sleep(.25)
        else:raise AssertionError(ms)
        assert ms['tasks'][1]['status']=='queued'
        assert req(mp+'/decision',{'phase':'plan','decision':'approve','snapshot_hash':ms['plan_hash']})[0]==200
        for _ in range(60):
            ms=req(mp)[1]
            if ms['delivery_ready']:break
            time.sleep(.25)
        else:raise AssertionError(ms)
        assert req(mp+'/decision',{'phase':'delivery','decision':'approve','snapshot_hash':ms['delivery_hash']})[0]==200
        assert req(mp)[1]['state']=='accepted'
        scheduled=dict(brief, title='Scheduled concepts', parallel_concepts=True,
                       start_utc='2099-12-20 01:00', due_utc='2099-12-20 02:00')
        code, preview=req('/v1/studio/missions/preview',scheduled)
        assert code==200 and [t['concept'] for t in preview['turns'][:2]]==['Concept A','Concept B']
        assert not any(t['depends_on'] for t in preview['turns'][:2])
        code, planned=req('/v1/studio/missions',dict(scheduled,preview_hash=preview['preview_hash']))
        assert code==202
        scheduled_path=f"/v1/studio/missions/{planned['workflow']}"
        time.sleep(1.3)
        delayed=req(scheduled_path)[1]
        assert req('/v1/studio/missions')[1][0]['scheduled'] is True
        assert all(task['status']=='queued' for task in delayed['tasks'])
        assert req(scheduled_path+'/decision', {'phase':'plan','decision':'reject','snapshot_hash':delayed['plan_hash']})[0]==200
        assert all(task['status']=='cancelled' for task in req(scheduled_path)[1]['tasks'])
        assert req('/v1/emergency-stop',{})[1]['paused'] is True
        assert req('/v1/audiovisual/plan',{'brief':'Roblox fire slash'},token=None)[0]==401
        code,av=req('/v1/audiovisual/plan',{'brief':'Roblox fire slash'})
        assert code==202 and len(av['tasks'])==4
        avs=req(f"/v1/audiovisual/{av['workflow']}")[1]
        assert [x['agent'] for x in avs['turns']]==['vfx-designer','sfx-designer','vfx-designer','sfx-designer']
        assert all(x['status']=='queued' for x in avs['turns'])
        assert req(f"/v1/audiovisual/{av['workflow']}/render",{'approved':True,'plan_hash':'invalid'})[0]==400
        for aid in av['tasks']: assert req(f'/v1/tasks/{aid}/cancel',{})[0]==200
        code, flow = req('/v1/workflows', {'title':'Mock file workflow','steps':[
            {'agent':'codex','prompt':'Prepare a script','resources':['test.luau']},
            {'agent':'claude','prompt':'Review the script','depends_on':[0],'resources':['test.luau']},
        ]})
        assert code == 202
        first, second = flow['tasks']
        assert req(f'/v1/tasks/{first}')[1]['status']=='queued'
        assert req(f'/v1/tasks/{first}/cancel',{})[0]==200
        assert req(f'/v1/tasks/{second}')[1]['status']=='queued'
        assert req(f'/v1/tasks/{first}/retry',{})[0]==200
        assert req('/v1/queue/pause',{'paused':False})[0]==200
        for _ in range(40):
            if req(f'/v1/tasks/{second}')[1]['status']=='completed':break
            time.sleep(.25)
        else: raise AssertionError('Dependent step did not complete')
        assert req(f'/v1/tasks/{first}')[1]['status']=='completed'
        assert req('/v1/project/file',{'path':'../test.luau'})[0]==400
        base = req('/v1/project/file',{'path':'test.luau'})[1]['base_hash']
        assert base == 'missing'
        fixture = pathlib.Path(env['NEXUS_PROJECT'])/'test.luau'
        assert req('/v1/proposals',{'task_id':t['id'],'path':'test.luau','base_hash':base,'content':'return 1\n'})[0]==400
        code, proposal = req('/v1/proposals',{'task_id':first,'path':'test.luau','base_hash':base,'content':'return 1\n'})
        assert code==200 and not fixture.exists()
        proposal_path = f"/v1/proposals/{proposal['id']}"
        fixture.write_text('return 2\n',encoding='utf-8')
        assert req(proposal_path+'/apply',{})[0]==409
        assert fixture.read_text(encoding='utf-8')=='return 2\n'
        fixture.unlink()
        assert req(proposal_path+'/apply',{})[0]==200
        assert fixture.read_text(encoding='utf-8')=='return 1\n'
        assert req(proposal_path+'/rollback',{})[0]==200 and not fixture.exists()
        code, audio = req('/v1/sfx',{'kind':'impact','duration':0.2})
        assert code==200
        with wave.open(str(audio['path']),'rb') as sample:
            assert (sample.getnchannels(), sample.getframerate(), sample.getnframes())==(1,22050,4410)
        assert req('/v1/queue/pause',{'paused':True})[0]==200
        chat = '/v1/company/chat'
        draft = {'instruction':'Improve the visuals and make Roblox combat feel more satisfying'}
        assert req(chat,draft,token=None)[0]==401
        assert req(chat,dict(draft,references=['../private.txt']))[0]==400
        code, first = req(chat,draft)
        assert code==202, first
        thread = f"{chat}/{first['thread']}"
        talk = req(thread)[1]
        assert talk['owner']=='CEO' and talk['stage']=='paused' and talk['context']['studio_inspection']=='not_run'
        owners = {t['agent'] for t in talk['tasks']}
        assert {'creative-director','technical-artist','artist','codex','claude','vfx-designer','sfx-designer'} <= owners
        assert len(owners)<24
        code, other = req(chat,{'instruction':'Create a gamepass icon','mode':'solo'})
        assert code==202 and len(other['tasks'])==1
        assert req(f"{chat}/{other['thread']}")[1]['tasks'][0]['agent']=='artist'
        long_threads = []
        marker = "\n\n--- CEO instruction section ---\n"
        for length, filler in [(10_000, "x"), (20_000, "🌙")]:
            prefix = "Create a gamepass icon.\n"
            suffix = "\nFinal requirement: keep the outline readable. "
            if length == 10_000:
                prefix += "x" * (7999 - len(prefix)) + "\nDesign synchronized sound effects. "
            instruction = prefix + filler * (length - len(prefix) - len(suffix)) + suffix
            assert len(instruction) == length
            code, long_chat = req(chat, {"instruction":instruction, "mode":"team" if length == 10_000 else "solo"})
            assert code == 202, (code, long_chat)
            long_path = f"{chat}/{long_chat['thread']}"
            result = req(long_path)[1]
            assert result["messages"][0]["instruction"] == instruction
            sections = [task for task in result["tasks"] if task["concept"] == "Instruction section"]
            assert len(sections) > 1
            assert "".join(task["prompt"].split(marker, 1)[1] for task in sections) == instruction
            assert {task["id"] for task in sections} <= set(result["tasks"][-1]["depends_on"])
            if length == 10_000:
                assert [task["agent"] for task in sections] == ["artist", "sfx-designer"]
            assert req(long_path+"/control", {"expected_revision":1, "command":"pause"})[0] == 200
            long_threads.append((long_path, instruction))
        assert req(chat, {"instruction":"x" * 20_001})[0] == 400
        correction = {'instruction':'Focus on the mobile combat HUD', 'mode':'economy', 'thread':first['thread']}
        assert req(chat,dict(correction,expected_revision=0))[0]==409
        code, next_revision = req(chat,dict(correction,expected_revision=1))
        assert code==202 and next_revision['revision']==2
        previous=f"/v1/studio/missions/{first['workflow']}"
        superseded=req(previous)[1]
        assert superseded['state']=='superseded'
        assert all(t['status']=='cancelled' for t in superseded['tasks'])
        assert req(previous+'/decision',{'phase':'plan','decision':'approve','snapshot_hash':talk['plan_hash']})[0]==409
        assert req(thread+'/control',{'expected_revision':1,'command':'stop'})[0]==409
        assert req(thread+'/control',{'expected_revision':2,'command':'pause'})[0]==200
        assert req('/v1/queue/pause',{'paused':False})[0]==200
        time.sleep(1.3)
        assert req(thread)[1]['paused'] and all(t['status']=='queued' for t in req(thread)[1]['tasks'])
        server.terminate()
        server.wait(timeout=10)
        for override in ({'NEXUS_MOCK':'0'}, {'NEXUS_VAULT':str(pathlib.Path(td)/'other-vault')}):
            mismatched = subprocess.run([binary,'serve'], env=dict(env,**override), capture_output=True, text=True, timeout=5)
            assert mismatched.returncode != 0 and 'separate NEXUS_DATA' in mismatched.stderr
        server=subprocess.Popen([binary,'serve'],env=env,cwd=root,stdout=subprocess.DEVNULL)
        for _ in range(50):
            try:
                if req('/health',token=None)[0]==200:break
            except OSError:time.sleep(.1)
        else: raise RuntimeError('Server did not restart')
        assert req(p)[1]['status']=='approved'
        restored = req(thread)[1]
        assert restored['revision']==2 and restored['paused'] and len(restored['messages'])==2
        assert req(thread+'/control',{'expected_revision':2,'command':'resume'})[0]==200
        assert req(thread+'/control',{'expected_revision':2,'command':'stop'})[0]==200
        for long_path, instruction in long_threads:
            restored_long = req(long_path)[1]
            assert restored_long["messages"][0]["instruction"] == instruction
            assert restored_long["paused"]
            assert req(long_path+"/control", {"expected_revision":1, "command":"resume"})[0] == 200
        for long_path, _ in long_threads:
            deadline = time.monotonic() + 12
            while not req(long_path)[1]["plan_ready"]:
                assert time.monotonic() < deadline, long_path
                time.sleep(.2)
        assert req(thread)[1]['state']=='cancelled'
        assert req(f"{chat}/{other['thread']}")[1]['state']=='planning'
        subprocess.check_call([binary,'key-revoke','1'],env=env)
        assert req('/v1/agents')[0]==401
        print('HTTP smoke test passed')
    finally:
        server.terminate();server.wait(timeout=10)
