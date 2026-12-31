import sys,json,zlib,struct,colorsys,math
from ground import load
f,out,x0,y0,x1,y1,scale=int(sys.argv[1]),sys.argv[2],*map(float,sys.argv[3:8])
b,p,l,e=load(f)
W,H=int((x1-x0)*scale),int((y1-y0)*scale)
buf=bytearray(bytes((25,25,30))*(W*H))
def px(x,y,c):
    if 0<=x<W and 0<=y<H: i=(y*W+x)*3; buf[i:i+3]=bytes(c)
def P(x,y): return int((x-x0)*scale),int((y1-y)*scale)
for (pl,t,tl,tr,bo,bl,br) in sorted(p):
    c=(160,160,160) if pl==0 else tuple(int(255*v) for v in colorsys.hsv_to_rgb((pl*0.37)%1,.55,.85))
    if t<=bo: continue
    for r in range(max(0,int((y1-t)*scale)),min(H-1,int((y1-bo)*scale))+1):
        y=min(max(y1-(r+.5)/scale,bo),t); k=(y-bo)/(t-bo)
        a=int((bl+(tl-bl)*k-x0)*scale); z=int((br+(tr-br)*k-x0)*scale)
        a=max(a,0); z=min(z,W-1)
        if z>=a: i=(r*W+a)*3; buf[i:i+3*(z-a+1)]=bytes(c)*(z-a+1)
G={'0':'757','1':'262','2':'xxx'}
F={'0':[7,5,5,5,7],'1':[2,6,2,2,7],'2':[7,1,7,4,7],'3':[7,1,7,1,7],'4':[5,5,7,1,1],'5':[7,4,7,1,7],'6':[7,4,7,5,7],'7':[7,1,1,1,1],'8':[7,5,7,5,7],'9':[7,5,7,1,7],'F':[7,4,7,4,4]}
def text(X,Y,s,c):
    for ch in s:
        for r,row in enumerate(F[ch]):
            for q in range(3):
                if row>>(2-q)&1:
                    for a in range(3):
                        for z in range(3): px(X+q*3+a,Y+r*3+z,c)
        X+=12
def dot(X,Y,c,n=4):
    for a in range(-n,n+1):
        for z in range(-n,n+1): px(X+a,Y+z,c)
def line(a,z,c):
    n=max(abs(a[0]-z[0]),abs(a[1]-z[1]),1)
    for i in range(n+1): px(a[0]+(z[0]-a[0])*i//n,a[1]+(z[1]-a[1])*i//n,c)
pts=json.loads(sys.argv[8]); off={}
for i,q in enumerate(pts):
    if i: line(P(*pts[i-1]),P(*q),(230,40,40))
for i,q in enumerate(pts):
    X,Y=P(*q); dot(X,Y,(200,0,0)); text(X+7,Y-7,str(i+1),(120,0,0))
for q in e:
    X,Y=P(*q); dot(X,Y,(0,200,255),7)
for i,q in enumerate(json.loads(sys.argv[9]) if len(sys.argv)>9 else []):
    X,Y=P(*q); dot(X,Y,(0,60,230)); text(X+7,Y-7,'F%d'%(i+1),(0,0,140))
raw=b''.join(b'\0'+bytes(buf[r*W*3:(r+1)*W*3]) for r in range(H))
ch=lambda t,d: struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
open(out,'wb').write(b'\x89PNG\r\n\x1a\n'+ch(b'IHDR',struct.pack('>IIBBBBB',W,H,8,2,0,0,0))+ch(b'IDAT',zlib.compress(raw))+ch(b'IEND',b''))
print(W,H)
