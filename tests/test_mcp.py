import json, os, pathlib, sys, tempfile, unittest
from unittest.mock import patch
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/'tools'))
from mcp_bridge import Client,run_scenario
import desktop_tools
FAKE='''import json,sys
for line in sys.stdin:
 m=json.loads(line)
 if 'id' not in m:continue
 method=m['method']
 if method=='initialize':r={'protocolVersion':'2025-06-18','capabilities':{'tools':{}},'serverInfo':{'name':'fixture','version':'1'}}
 elif method=='tools/list':r={'tools':[{'name':'get_studio_state','inputSchema':{'type':'object'}}]}
 else:r={'content':[{'type':'text','text':'fixture only'}]}
 print(json.dumps({'jsonrpc':'2.0','id':m['id'],'result':r}),flush=True)
'''
class Tests(unittest.TestCase):
 def test_studio_status_uses_only_discovered_read_only_allowlist(self):
  with tempfile.TemporaryDirectory() as td:
   root=pathlib.Path(td)
   server=root/'fake.py'
   server.write_text(FAKE,encoding='utf-8')
   config=root/'mcp.json'
   spec={'command':sys.executable,'args':[str(server)],'allowedTools':['get_studio_state']}
   config.write_text(json.dumps({'mcpServers':{'Roblox_Studio':spec}}),encoding='utf-8')
   with patch.object(desktop_tools,'CONFIG',config):
    self.assertEqual(desktop_tools.mcp('mcp-status','Roblox_Studio')['studio_status'],
                     [{'tool':'get_studio_state','text':'fixture only'}])
    spec['allowedTools']=['execute_luau']
    config.write_text(json.dumps({'mcpServers':{'Roblox_Studio':spec}}),encoding='utf-8')
    with self.assertRaisesRegex(ValueError,'No allowlisted'):
     desktop_tools.mcp('mcp-status','Roblox_Studio')
 def test_company_reads_require_matching_project_allowlist_and_schema(self):
  with tempfile.TemporaryDirectory() as td, patch.dict(os.environ,{'NEXUS_PROJECT':'/tmp/nonexistent'}):
   available={'script_read':{'type':'object','properties':{'path':{'type':'string'}},'required':['path']}}
   call={'tool':'script_read','arguments':{'path':'game.Workspace.Module'}}
   spec={'companyInspection':{'project':td,'reads':[call]}}
   self.assertEqual(desktop_tools.company_reads(spec,available,{'script_read'}),[])
   with patch.dict(os.environ,{'NEXUS_PROJECT':td}):
    self.assertEqual(desktop_tools.company_reads(spec,available,{'script_read'}),[('script_read',call['arguments'])])
    self.assertEqual(desktop_tools.company_reads(spec,available,set()),[])
    call['arguments']['path']=3
    self.assertEqual(desktop_tools.company_reads(spec,available,{'script_read'}),[])
 def test_subprocess_arguments_cannot_expand_application_secrets(self):
  with patch.dict(os.environ, {'GROQ_API_KEY':'fixture-credential'}):
   for arg in ['$GROQ_API_KEY', '${GROQ_API_KEY}', '%groq_api_key%']:
    with self.assertRaisesRegex(ValueError,'must not reference application credentials'):
     Client({'command':sys.executable,'args':[arg]})
 def test_protocol(self):
  with tempfile.TemporaryDirectory() as td:
   path=pathlib.Path(td)/'fake.py';path.write_text(FAKE)
   with Client({'command':sys.executable,'args':[str(path)]}) as c:
    self.assertEqual(c.tools()[0]['name'],'get_studio_state')
    self.assertEqual(run_scenario(c,[{'tool':'get_studio_state'}],{'get_studio_state'})[0]['result']['content'][0]['text'],'fixture only')
    with self.assertRaises(ValueError):run_scenario(c,[{'tool':'execute_luau'}],{'get_studio_state'})
   self.assertIsNotNone(c.p.poll())
   self.assertFalse(c.reader.is_alive())
if __name__=='__main__':unittest.main()
