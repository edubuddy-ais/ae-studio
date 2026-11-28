"""Offline original radial, ring and streak texture PNG generator (RGBA)."""
import math,struct,zlib,pathlib,os,uuid

def chunk(tag,data):return struct.pack('>I',len(data))+tag+data+struct.pack('>I',zlib.crc32(tag+data)&0xffffffff)
def generate(kind='ring',size='256'):
    n=int(size)
    if kind not in ('ring','glow','streak') or n not in (64,128,256,512):raise ValueError('Invalid preset or size')
    raw=bytearray()
    for j in range(n):
        raw.append(0)
        for i in range(n):
            x=(i+.5)*2/n-1;y=(j+.5)*2/n-1;r=math.hypot(x,y)
            if kind=='ring':a=math.exp(-((r-.63)/.085)**2)*min(1,max(0,(1-r)*8))
            elif kind=='glow':a=max(0,1-r)**2
            else:a=math.exp(-(y/.13)**2)*max(0,1-abs(x))**1.5
            raw.extend((255,255,255,int(255*max(0,min(1,a)))))
    out=pathlib.Path(os.environ.get('NEXUS_DATA','data'))/'generated-vfx';out.mkdir(parents=True,exist_ok=True);p=out/f'{kind}-{uuid.uuid4().hex[:10]}.png'
    p.write_bytes(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>2I5B',n,n,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(raw,9))+chunk(b'IEND',b''))
    return {'path':str(p.resolve()),'format':'RGBA PNG','ai_tokens':0}
