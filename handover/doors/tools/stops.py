import json,sys,math
f=sys.argv[1]; who=int(sys.argv[2]); party=[19,20,21,22]
pos={};rows=[];side={};dead={}
last=None
foes=set();died=[]
hist=[]
for l in open(f,encoding='utf8'):
    try:d=json.loads(l)
    except: continue
    t=d['t']/1000;k=d['is']
    if t>703: break
    if k=='seen': side[d['agent']]=d['side']; dead.pop(d['agent'],None)
    elif k=='gone':
        for a in d['agents']: side.pop(a,None); pos.pop(a,None) if a not in party and a!=who else None
    elif k=='died':
        if side.get(d['agent'])=='foe': died.append((t,d['agent'],pos.get(d['agent'])))
        dead[d['agent']]=1
    elif k=='places':
        for a in d['all']: pos[a['a']]=(a['x'],a['y'])
        if who in pos: hist.append((t,pos[who],[pos.get(p) for p in party],[(math.dist(pos[who],pos[a]),a) for a in side if side[a]=='foe' and a in pos and a not in dead]))
# stops: still for >1.0s
i=0;n=len(hist)
while i<n:
    j=i
    while j+1<n and math.dist(hist[j+1][1],hist[i][1])<20: j+=1
    if hist[j][0]-hist[i][0]>=1.0:
        t0,t1=hist[i][0],hist[j][0]; p=hist[i][1]
        def ds(h): return [round(math.dist(p,q)) if q else None for q in h[2]]
        within=None
        for h in hist[i:j+1]:
            m=min(x for x in ds(h) if x is not None)
            if m<=1250:
                if within is None: within=h[0]
            else: within=None
        nf=sorted(hist[j][3])[:3]
        # when last foe within 1300 of him alive
        lf=None
        for h in hist[i:j+1]:
            if any(x[0]<1400 for x in h[3]): lf=h[0]
        kills=[(round(t,1),a,round(math.dist(p,q)) if q else None) for t,a,q in died if t0-1<=t<=t1+0.1]
        print('%6.1f-%6.1f (%4.1f s) at %6d,%6d player/heroes at begin %s end %s; within 1250 since %s; last live foe within 1400 at %s; nearest foes at end %s; kills %s'%(t0,t1,t1-t0,p[0],p[1],ds(hist[i]),ds(hist[j]),within and round(within,1),lf and round(lf,1),[(round(x),a) for x,a in nf],kills))
        i=j+1
    else: i+=1
