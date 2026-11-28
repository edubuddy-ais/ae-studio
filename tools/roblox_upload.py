"""Owner-confirmed Roblox Assets API upload, no place publish and no automatic retry.
https://create.roblox.com/docs/cloud/guides/usage-assets
"""
import json,os,pathlib,re,time,urllib.request,urllib.error,uuid,hashlib
from agent_playtest import HTTP
BASE='https://apis.roblox.com/assets/v1/'
TYPES={'Model':{'.fbx':'model/fbx','.glb':'model/gltf-binary','.rbxm':'model/x-rbxm','.rbxmx':'model/x-rbxm'},'Animation':{'.rbxm':'model/x-rbxm','.rbxmx':'model/x-rbxm'},'Audio':{'.wav':'audio/wav','.mp3':'audio/mpeg','.ogg':'audio/ogg','.flac':'audio/flac'},'Image':{'.png':'image/png','.jpg':'image/jpeg','.jpeg':'image/jpeg'}}
def request(path,key,data=None,content_type=None):
    headers={'x-api-key':key}
    if content_type:headers['Content-Type']=content_type
    try:
        with HTTP.open(urllib.request.Request(BASE+path,data=data,headers=headers),timeout=45) as r:return json.loads(r.read(2_000_000))
    except urllib.error.HTTPError as e:raise RuntimeError(f'Roblox HTTP {e.code}; inspect Creator Dashboard before retrying') from None

def prepare(s):
    if s.get('confirm_permanent_upload') is not True or s.get('confirm_rights_and_permissions') is not True:raise ValueError('Explicit owner approval and rights required')
    p=pathlib.Path(s['file']).resolve(strict=True);kind=s['type'];mime=TYPES.get(kind,{}).get(p.suffix.lower());owner=s['creator_type'];oid=str(s['creator_id']);name=s['name'];desc=s.get('description','Created with Ae Studio')
    if not mime or owner not in ('userId','groupId') or not re.fullmatch(r'[1-9][0-9]{0,19}',oid):raise ValueError('Unsupported asset type, format or creator')
    if not isinstance(name,str) or not 1<=len(name)<=50 or not isinstance(desc,str) or len(desc)>500:raise ValueError('Invalid name/description')
    if not p.is_file() or not 0<p.stat().st_size<=20_000_000:raise ValueError('File must be at most 20 MB')
    payload=p.read_bytes()
    if hashlib.sha256(payload).hexdigest()!=s.get('sha256'):raise ValueError('Asset differs from approved SHA-256')
    meta={'assetType':kind,'displayName':name,'description':desc,'creationContext':{'creator':{owner:oid},'expectedPrice':0}}
    boundary='ae'+uuid.uuid4().hex;filename='asset'+p.suffix.lower()
    body=(f'--{boundary}\r\nContent-Disposition: form-data; name="request"\r\nContent-Type: application/json\r\n\r\n'.encode()+json.dumps(meta).encode()+f'\r\n--{boundary}\r\nContent-Disposition: form-data; name="fileContent"; filename="{filename}"\r\nContent-Type: {mime}\r\n\r\n'.encode()+payload+f'\r\n--{boundary}--\r\n'.encode())
    return body,'multipart/form-data; boundary='+boundary

def upload_spec(filename):
    s=json.loads(pathlib.Path(filename).read_text(encoding='utf-8-sig'));body,ctype=prepare(s);key=os.environ['ROBLOX_API_KEY']
    d=pathlib.Path(os.environ.get('NEXUS_DATA','data'))/'uploads';d.mkdir(parents=True,exist_ok=True)
    # Record the intent before POST; avoid automatic retries after uncertain outcomes.
    log=d/(uuid.uuid4().hex+'.json');record={'type':s['type'],'name':s['name'],'sha256':s['sha256'],'state':'submitting'};log.write_text(json.dumps(record),encoding='utf-8')
    result=request('assets',key,body,ctype);record['operation']=result;log.write_text(json.dumps(record),encoding='utf-8')
    path=result.get('path','')
    if not re.fullmatch(r'operations/[A-Za-z0-9_-]+',path):return {'operation':result,'warning':'Check Creator Dashboard; do not resubmit automatically'}
    for _ in range(12):
        if result.get('done'):break
        time.sleep(3);result=request(path,key);record['operation']=result;log.write_text(json.dumps(record),encoding='utf-8')
    return {'operation':result,'receipt':str(log),'note':'Check moderation, rig/animation compatibility and in-game permissions. No place was published.'}
