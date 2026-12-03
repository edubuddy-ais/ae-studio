import base64, hashlib, json, os, pathlib, sys, tempfile, unittest, struct
from unittest.mock import patch
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/'tools'))
import agent_playtest as a
from mcp_bridge import validate_call_arguments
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
 def test_glb_preview_checks_embedded_image_scope_and_dimensions(self):
  from desktop_tools import embedded_preview_materials
  binary = b'\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR' + struct.pack('>II', 32, 64) + bytes(9)
  view = {'buffer':0,'byteLength':len(binary)}
  image = {'bufferView':0,'mimeType':'image/png'}
  doc = {'buffers':[{'byteLength':len(binary)}], 'bufferViews':[view], 'images':[image]}
  embedded_preview_materials(doc,binary)
  for changed in [dict(doc,images=[dict(image,uri='../outside.png')]),
                  dict(doc,buffers=[{'uri':'other.bin'}]), dict(doc,bufferViews=[dict(view,byteOffset=1)])]:
   with self.assertRaises(ValueError): embedded_preview_materials(changed,binary)
  with self.assertRaises(ValueError):
   embedded_preview_materials(doc,binary[:16]+struct.pack('>II',65536,65536)+binary[24:])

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
 def test_scripted_regression_uses_fresh_console_and_no_model(self):
  p=profile()
  p['confirmed_send_screenshots']=False
  p['regression']={'sequence':['walk'],'expect_console':['READY'],'reject_console':['ERROR']}
  a.validate_profile(p,'pc')
  for logs,success in [
   (['READY','READY','READY\nREADY'],True),
   (['READY','READY','READY'],False),
   (['READY','READY','READY\nREADY\nERROR'],False),
  ]:
   with self.subTest(logs=logs),tempfile.TemporaryDirectory() as td,patch.dict(os.environ,{'NEXUS_DATA':td}):
    fake=Fake()
    observed=iter(logs)
    original=fake.call
    def tool(name,args):
     result=original(name,args)
     if name=='get_console_output':result={'content':[{'type':'text','text':next(observed)}]}
     return result
    calls=[]
    def api(path,body):
     calls.append((path,body))
     self.assertNotIn('/vision',path)
     return {'id':19,'context':''} if path.endswith('/begin') else {'status':'awaiting_approval'}
    with patch.object(fake,'call',side_effect=tool),patch.object(a,'local',api),patch.object(a,'choose',side_effect=AssertionError('Must run without inference')):
     if success:
      self.assertEqual(a.one(fake,p,'18-plus','pc'),19)
     else:
      with self.assertRaisesRegex(RuntimeError,'Console assertions failed'):
       a.one(fake,p,'18-plus','pc')
    self.assertIs(calls[0][1]['deterministic'],True)
    self.assertIs(calls[-1][1]['success'],success)
    self.assertEqual(json.loads(calls[-1][1]['report'])['mode'],'studio_console_regression')
    self.assertEqual(fake.calls[-1],('start_stop_play',{'mode':'stop'}))
    self.assertTrue((pathlib.Path(td)/'playtests/19/01.json').is_file())
 def test_studio_profile_revalidates_discovered_schema(self):
  with self.assertRaisesRegex(ValueError,'required'):
   validate_call_arguments({'type':'object','required':['studio_id']},{},'set_active_studio')
  schema={'type':'object','properties':{'mode':{'type':'string','enum':['start','stop']}}}
  validate_call_arguments(schema,{'mode':'start'},'start_stop_play')
  with self.assertRaisesRegex(ValueError,'supported values'):
   validate_call_arguments(schema,{'mode':'reset'},'start_stop_play')
 def test_measurements_require_fresh_in_range_values(self):
  limits = {'frame_ms': {'min': 0, 'max': 25}}
  baseline = a.runtime_measurements('DRZ_METRIC frame_ms=16', limits)
  self.assertFalse(a.measurement_results(baseline - baseline, limits)['frame_ms']['passed'])
  current = a.runtime_measurements('DRZ_METRIC frame_ms=16\nDRZ_METRIC frame_ms=31', limits)
  observed = a.measurement_results(current - baseline, limits)['frame_ms']
  self.assertEqual(observed['observed_max'], 31)
  self.assertFalse(observed['passed'])
  current = a.runtime_measurements('DRZ_METRIC frame_ms=16\nDRZ_METRIC frame_ms=21', limits)
  self.assertTrue(a.measurement_results(current - baseline, limits)['frame_ms']['passed'])
 def test_discovery_refuses_multiple_start_controls(self):
  with self.assertRaisesRegex(ValueError, 'ambiguous'):
   a.discover_play_controls({'properties': {
    'mode': {'type': 'string', 'enum': ['play', 'stop']},
    'start': {'type': 'boolean'},
   }})
 def test_upload_preflight(self):
  with tempfile.TemporaryDirectory() as td:
   p=pathlib.Path(td)/'file.fbx';p.write_bytes(b'fixture');s={'file':str(p),'type':'Model','creator_type':'userId','creator_id':'1','name':'Fixture','sha256':hashlib.sha256(b'fixture').hexdigest(),'confirm_permanent_upload':True,'confirm_rights_and_permissions':True}
   body,ctype=prepare(s);self.assertIn(b'fileContent',body);self.assertIn(b'"expectedPrice": 0',body);self.assertIn('multipart/form-data',ctype);p.write_bytes(b'changed')
   with self.assertRaises(ValueError):prepare(s)
if __name__=='__main__':unittest.main()
