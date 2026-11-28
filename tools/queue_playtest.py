"""Queue six independent *text-evidence* reviews after a real tool run. No fake playtest claim."""
import argparse,json,pathlib,urllib.request,os
p=argparse.ArgumentParser();p.add_argument('evidence');p.add_argument('--device',choices=['pc','mobile'],required=True);p.add_argument('--port',type=int,default=47831);a=p.parse_args()
key=os.environ['AE_LOCAL_API_KEY']; raw=json.loads(pathlib.Path(a.evidence).read_text(encoding='utf-8'))
# Images are retained on disk; text-only reviewers must not claim to have seen them.
def slim(x):
    if isinstance(x,dict):
        if x.get('type') in ('image','audio','video'):return {'type':x['type'],'note':'Binary evidence retained locally; not visible to text reviewer'}
        return {k:slim(v) for k,v in x.items() if k not in ('data','blob')}
    if isinstance(x,list):return [slim(v) for v in x[:80]]
    if isinstance(x,str):return x[:3000]
    return x
text=json.dumps(slim(raw),ensure_ascii=False)[:14000]
steps=[]
for age in ['8-10','13-16','18-plus']:
    steps.append({'agent':f'{a.device}-{age}','prompt':f'Review recorded {a.device} session evidence from your simulated age group. Distinguish observations from hypotheses. No claims about actual touch feel, no edits. Report reproduction steps, healthy enjoyment, confusing controls, and suggested fixes for owner approval.\nEvidence:\n{text[:5000]}','skills':['roblox-playtesting'],'resources':['studio-session']})
req=urllib.request.Request(f'http://127.0.0.1:{a.port}/v1/workflows',data=json.dumps({'title':f'{a.device} evidence reviews','steps':steps}).encode(),headers={'Authorization':'Bearer '+key,'Content-Type':'application/json'})
with urllib.request.urlopen(req,timeout=10) as r:print(r.read().decode())
