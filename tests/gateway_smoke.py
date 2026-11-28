"""Offline contract test for compiled NEXUS; fake gateway, no real API keys."""
import json, os, pathlib, shutil, socket, subprocess, sys, tempfile, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.request import Request, urlopen
from urllib.error import HTTPError

binary = pathlib.Path(sys.argv[1]).resolve()
root = pathlib.Path(__file__).resolve().parents[1]
fake_key = 'freellmapi-test-only-not-a-real-key'
seen = []
discoveries = []
class Gateway(BaseHTTPRequestHandler):
    def log_message(self, *args): pass
    def do_GET(self):
        if self.path != '/v1/models':
            self.send_error(404); return
        auth = self.headers.get('Authorization')
        if auth != 'Bearer '+fake_key:
            self.send_error(401); return
        discoveries.append(self.path)
        data = json.dumps({'data':[{'id':'fixture-vision'},{'id':'fixture-text'},{'id':'fixture-vision'},{'id':'reflected-'+fake_key}]}).encode()
        self.send_response(200); self.send_header('Content-Type','application/json'); self.send_header('Content-Length',str(len(data))); self.end_headers(); self.wfile.write(data)
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        if self.path != '/v1/chat/completions' or self.headers.get('Authorization') != 'Bearer '+fake_key:
            self.send_error(401); return
        seen.append(body)
        if len(seen) > 8:
            self.send_error(429); return
        data = json.dumps({'choices':[{'message':{'content':'Synthetic test report; no gameplay performed'}}]}).encode()
        self.send_response(200); self.send_header('Content-Type','application/json'); self.send_header('X-Routed-Via','mock/free'); self.send_header('Content-Length',str(len(data))); self.end_headers(); self.wfile.write(data)

gateway = ThreadingHTTPServer(('127.0.0.1',0),Gateway)
threading.Thread(target=gateway.serve_forever,daemon=True).start()
try:
    with tempfile.TemporaryDirectory() as td:
        vault = pathlib.Path(td) / 'vault'
        shutil.copytree(root / 'knowledge' / 'vault', vault)
        with socket.socket() as sock:
            sock.bind(('127.0.0.1',0)); port=sock.getsockname()[1]
        env = dict(os.environ,NEXUS_DATA=td,NEXUS_PORT=str(port),NEXUS_MOCK='0',NEXUS_KNOWLEDGE=str(root/'knowledge'),NEXUS_PROJECT=str(pathlib.Path(td)/'project'),NEXUS_VAULT=str(vault),FREELLMAPI_API_KEY=fake_key,NEXUS_REVIEWER_ROUTE='freellmapi',NEXUS_FREELLMAPI_PORT=str(gateway.server_port),NEXUS_FREELLMAPI_MODEL='auto:reviewers',NEXUS_FREELLMAPI_FREE_ONLY_CONFIRMED='1',NEXUS_DAILY_REQUESTS='20')
        key=subprocess.check_output([binary,'key-create','gateway-test'],env=env,text=True).splitlines()[-1]
        server=subprocess.Popen([binary,'serve'],env=env,cwd=root,stdout=subprocess.DEVNULL)
        def req(path,body=None):
            r=Request(f'http://127.0.0.1:{port}'+path,headers={'Authorization':'Bearer '+key,'Content-Type':'application/json'},data=None if body is None else json.dumps(body).encode())
            with urlopen(r,timeout=4) as response: return json.load(response)
        def finished(agent):
            task=req('/v1/tasks',{'agent':agent,'prompt':'Review control evidence','skills':[]})
            for _ in range(100):
                t=req('/v1/tasks/'+str(task['id']))
                if t['status'] not in ('queued','running'):return t
                time.sleep(.2)
            raise AssertionError('Timed out')
        try:
            for _ in range(50):
                try: req('/health');break
                except OSError:time.sleep(.1)
            else:raise AssertionError('Backend not started')
            assert req('/v1/providers')['freellmapi']['configured']
            check = '/v1/providers/check'
            for body in ({'key':'unknown-local-fixture'}, {'provider':'groq','key':fake_key}):
                try:
                    req(check,body)
                except HTTPError as e:
                    assert e.code == 400
                else:
                    raise AssertionError('Unexpected provider auto-detection')
            assert not discoveries and not seen
            expected = {'provider':'freellmapi','models':['fixture-text','fixture-vision'],'partial':False}
            assert req(check,{'key':fake_key}) == expected
            assert req(check,{'provider':'freellmapi'}) == expected
            assert len(discoveries)==2 and not seen
            staged = req(check,{'key':fake_key,'authorize_configuration':True})
            activate = '/v1/providers/activate'
            selection = {'provider':'freellmapi','discovery':staged['discovery'],'model':'fixture-text'}
            for invalid in (selection, dict(selection,confirm_free=True,model='not-discovered')):
                try:
                    req(activate,invalid)
                except HTTPError as e:
                    assert e.code == 400
                else:
                    raise AssertionError('Accepted an unconfirmed or undiscovered reviewer')
            same = dict(selection,confirm_free=True)
            actual = req(activate,same)
            assert actual['model']=='fixture-text' and 'key' not in actual
            try:
                req(activate,same)
            except HTTPError as e:
                assert e.code == 400
            else:
                raise AssertionError('Replayed the consumed discovery')
            assert req('/v1/providers')['freellmapi']['managed']
            for agent in ('pc-8-10','pc-13-16','pc-18-plus','mobile-8-10','mobile-13-16','mobile-18-plus'):
                t=finished(agent)
                assert t['status']=='awaiting_approval',t
                assert 'mock/free' in t['result'] and 'Synthetic test report' in t['result']
                assert agent in seen[-1]['messages'][0]['content']
                assert seen[-1]['model']=='fixture-text' and seen[-1]['stream'] is False
                assert req('/v1/tasks/'+str(t['id'])+'/decision',{'decision':'approved'})['changes_applied'] is False
            for agent, tokens in (('game-designer', 1800), ('freellmapi-light', 768)):
                t = finished(agent)
                assert t['status'] == 'completed', t
                assert 'Synthetic test report' in t['result']
                assert seen[-1]['model'] == 'fixture-text' and seen[-1]['max_tokens'] == tokens
            assert len(seen)==8
            t=finished('pc-8-10'); assert t['status']=='failed' and '429' in t['result']; assert len(seen)==9
            assert req('/v1/providers/freellmapi/disconnect',{})['disconnected']
            t=finished('pc-8-10')
            assert t['status']=='failed' and 'selected reviewer' in t['result']
            assert len(seen)==9, 'Disconnected connection fell back to the environment key'
            print('Gateway smoke test passed')
        finally:
            server.terminate(); server.wait(timeout=10)
finally:
    gateway.shutdown();gateway.server_close()
