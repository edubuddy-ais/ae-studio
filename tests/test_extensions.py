import base64, hashlib, json, os, pathlib, sys, tempfile, unittest, struct
from unittest.mock import patch
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/'tools'))
import agent_playtest as a
from vfx_texture import generate
from roblox_upload import prepare

def profile():
 return {'device':'pc','confirmed_test_copy':True,'confirmed_device_mode':True,'confirmed_send_screenshots':True,'scenario':'Walk and inspect','max_actions':1,'select':{'tool':'set_active_studio','arguments':{'id':'fixture'}},'start':{'tool':'start_stop_play','arguments':{'mode':'start'}},'stop':{'tool':'start_stop_play','arguments':{'mode':'stop'}},'capture':{'tool':'screen_capture','arguments':{}},'console':{'tool':'get_console_output','arguments':{}},'actions':{'walk':{'tool':'user_keyboard_input','arguments':{'fixture':'walk'}}}}
class Fake:
 def __init__(self):self.calls=[]
 def call(self,n,args):
  self.calls.append((n,args));return {'content':[{'type':'text','text':'fixture only'}, {'type':'image','mimeType':'image/png','data':base64.b64encode(b'\x89PNG\r\n\x1a\nfixture').decode()}]} if n=='screen_capture' else {'content':[{'type':'text','text':'fixture only'}]}
class Tests(unittest.TestCase):
 def test_texture(self):
  with tempfile.TemporaryDirectory() as td,patch.dict(os.environ,{'NEXUS_DATA':td}):
   p=pathlib.Path(generate('ring','64')['path']);data=p.read_bytes();self.assertEqual(data[:8],b'\x89PNG\r\n\x1a\n');self.assertEqual(struct.unpack('>2I',data[16:24]),(64,64));self.assertGreater(len(data),100)
 def test_profile(self):
  p=profile();a.validate_profile(p,'pc');p['actions']['bad']={'tool':'execute_luau','arguments':{}}
  with self.assertRaises(ValueError):a.validate_profile(p,'pc')
 def test_no_image_url(self):
  t,images=a.evidence_parts({'content':[{'type':'image','mimeType':'image/png','data':'https://example.com/image.png'}]});self.assertEqual(images,[])
 def test_evidence_redacts_configured_credentials(self):
  with patch.dict(os.environ,{'GROQ_API_KEY':'fixture-secret-value'}):
   text,_=a.evidence_parts({'content':[{'type':'text','text':'console fixture-secret-value'}]})
  self.assertEqual(text,'console [REDACTED]')
 def test_sequence_and_stop(self):
  fake=Fake();calls=[]
  def local(path,body):
   calls.append((path,body));return {'id':7,'context':'fixture vault'} if path.endswith('/begin') else {'status':'awaiting_approval'}
  with tempfile.TemporaryDirectory() as td,patch.dict(os.environ,{'NEXUS_DATA':td}),patch.object(a,'local',local),patch.object(a,'choose',side_effect=[{'action':'walk','observation':'fixture'},{'report':'fixture only'}]):
   self.assertEqual(a.one(fake,profile(),'8-10','pc'),7)
   self.assertEqual(fake.calls[-1],('start_stop_play',{'mode':'stop'}));self.assertTrue(calls[-1][1]['success']);self.assertTrue((pathlib.Path(td)/'playtests/7/00.png').exists())
 def test_failure_stops(self):
  fake=Fake();calls=[]
  def local(path,body):
   calls.append((path,body));return {'id':8,'context':'fixture'} if path.endswith('/begin') else {}
  with tempfile.TemporaryDirectory() as td,patch.dict(os.environ,{'NEXUS_DATA':td}),patch.object(a,'local',local),patch.object(a,'choose',side_effect=RuntimeError('fixture error')):
   with self.assertRaises(RuntimeError):a.one(fake,profile(),'8-10','pc')
   self.assertEqual(fake.calls[-1],('start_stop_play',{'mode':'stop'}));self.assertFalse(calls[-1][1]['success'])
 def test_backend_rejection_is_not_reported_as_review_ready(self):
  fake=Fake()
  def local(path,body):
   return {'id':9,'context':'fixture'} if path.endswith('/begin') else {'status':'failed'}
  with tempfile.TemporaryDirectory() as td,patch.dict(os.environ,{'NEXUS_DATA':td}),patch.object(a,'local',local),patch.object(a,'choose',side_effect=[{'action':'finish'},{'report':'fixture'}]):
   with self.assertRaisesRegex(RuntimeError,'did not reach review'):
    a.one(fake,profile(),'8-10','pc')
  self.assertEqual(fake.calls[-1],('start_stop_play',{'mode':'stop'}))
 def test_upload_preflight(self):
  with tempfile.TemporaryDirectory() as td:
   p=pathlib.Path(td)/'file.fbx';p.write_bytes(b'fixture');s={'file':str(p),'type':'Model','creator_type':'userId','creator_id':'1','name':'Fixture','sha256':hashlib.sha256(b'fixture').hexdigest(),'confirm_permanent_upload':True,'confirm_rights_and_permissions':True}
   body,ctype=prepare(s);self.assertIn(b'fileContent',body);self.assertIn(b'"expectedPrice": 0',body);self.assertIn('multipart/form-data',ctype);p.write_bytes(b'changed')
   with self.assertRaises(ValueError):prepare(s)
if __name__=='__main__':unittest.main()
