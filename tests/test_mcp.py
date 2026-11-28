import json, os, pathlib, sys, tempfile, unittest
from unittest.mock import patch
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/'tools'))
from mcp_bridge import Client,run_scenario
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
