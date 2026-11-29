"""Rebuild the native company's transparent employee atlases."""
from pathlib import Path
import json
import math
from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parents[2] / "src/desktop_assets"
families=["claude","codex","gemini","chatgpt","deepseek","grok","astra","sol","elevenlabs","ropilot"]
colors=["#fc8f55","#e3ecff","#9bb9ff","#b9eadd","#74bcfc","#d0cfed","#b897fa","#ffcf68","#80dfd9","#a9bacf"]
states="idle blink walk_left walk_right walk_up walk_down sit stand code talk think research draw model animate vfx audio test celebrate error sleep".split()
for k,name in enumerate(families):
    atlas=Image.new("RGBA",(48*4,48*len(states)))
    for row,state in enumerate(states):
        for frame in range(4):
            im=Image.new("RGBA",(48,48));p=ImageDraw.Draw(im)
            c=colors[k]; ink="#25273a"
            if k in (2,6,7,0):
                points=[];n={0:10,2:4,6:5,7:10}[k]
                for i in range(n*2):
                    a=math.pi*i/n-math.pi/2
                    radius=19 if i%2==0 else (15 if k in (0,7) else 9)
                    points.append((2*round((24+radius*math.cos(a))/2),2*round((23+radius*math.sin(a))/2)))
                p.polygon(points,fill=c,outline=ink)
            elif k in (1,3):
                for box in [(5,17,26,34),(14,7,34,32),(24,14,42,34)]:p.ellipse(box,fill=c,outline=ink)
                p.rectangle((11,21,36,32),fill=c)
                if k==3:
                    for dx in (13,19,25):p.arc((dx,11,dx+11,23),180,340,fill="#558777",width=2)
            elif k==4:
                p.ellipse((6,14,34,35),fill=c,outline=ink);p.polygon([(30,22),(42,12),(41,25),(32,29)],fill=c)
            elif k==8:
                for i,h in enumerate([7,14,18,11,7]):p.rounded_rectangle((6+i*7,24-h,11+i*7,25+h),2,fill=c)
            else:
                p.rounded_rectangle((7,11,40,35),7,fill=ink,outline=c,width=2)
                if k==9:p.rectangle((18,7,28,12),fill=c)
            eye="#f4f8ff" if k in (5,9) else ink
            if state not in ('walk_up',):
                if k==1:p.line([(17,19),(21,23),(17,27)],fill=eye,width=2);p.rectangle((24,26,30,27),fill=eye)
                else:
                    for x in (17,28):p.rectangle((x,22,x+2,22 if state=="sleep" or state=="blink" and frame in (1,2) else 25),fill=eye)
            if k==0 or state in ("code","test"):p.polygon([(25,29),(41,29),(38,38),(20,38)],fill=ink);p.point((32,33),fill="white")
            if state=="research":
                p.polygon([(23,27),(31,29),(38,26),(38,34),(31,37),(23,34)],fill="#eee2ba")
                p.line((31,29,31,35),fill="#a67873")
            elif state=="draw":
                p.line((30+frame,33,38+frame,23),fill="#ffd484",width=3)
                p.point((29+frame,34),fill="#242238")
            elif state=="model":
                cx=36;cy=13;w=[5,4,3,4][frame]
                p.polygon([(cx-w,cy),(cx,cy-4),(cx+w,cy),(cx,cy+4)],fill="#9be9dd")
                p.polygon([(cx-w,cy),(cx,cy+4),(cx,cy+10),(cx-w,cy+5)],fill="#61a7be")
                p.polygon([(cx,cy+4),(cx+w,cy),(cx+w,cy+5),(cx,cy+10)],fill="#787bb8")
            elif state=="animate":
                p.ellipse((36,12+frame*2,41,17+frame*2),fill="#ebbb85")
            elif state in ("audio","test"):
                for j in range(4):p.rectangle((33+j*2,17-(j+frame)%4*2,34+j*2,19),fill="#62cdc6")
            elif state in ("vfx","celebrate"):
                for x,y in [(7,9),(36,7),(39,21)]:
                    n=(frame+x)%3;p.line((x-n,y,x+n,y),fill="#ffe9a5");p.line((x,y-n,x,y+n),fill="#fbbe91")
            elif state in ("think","error","talk"):
                p.rounded_rectangle((33,3,45,14),3,fill="#eee8ff")
                p.text((35,2),{"think":"?","error":"!","talk":"."}[state],fill=ink)
            if state in ("walk_left","walk_right","walk_up","walk_down"):
                for x,offset in [(16,frame%2),(27,(frame+1)%2)]:p.rectangle((x,32+offset*2,x+4,35+offset*2),fill=c)
                if state=="walk_left":im=im.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
            if state=="sleep":
                p.text((35,5-frame),"z",fill="#e6d9ef")
            dy=([0,-1,0,1][frame] if state!="sleep" else 1)+(2 if state=="sit" else 0)
            dx=([-1,0,1,0][frame] if state.startswith("walk") else 0)
            atlas.alpha_composite(im,(frame*48+dx,row*48+dy))
    atlas.save(OUT/f"employee-{name}.png",optimize=True)
(OUT/"employee-atlas.json").write_text(json.dumps({"size":48,"frames":4,"fps":5,"states":states,"families":families},indent=2)+"\n")
