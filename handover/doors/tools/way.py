# The way of an agent between two times, with as few points as follow it to 70
import json,sys,math
f=sys.argv[1];a0=int(sys.argv[2]);spans=[tuple(map(float,x.split('-'))) for x in sys.argv[3:]]
tr=[]
for l in open(f,encoding='utf8'):
    try:d=json.loads(l)
    except: continue
    if d['is']!='places': continue
    t=d['t']/1000
    for a in d['all']:
        if a['a']==a0:
            p=(a['x'],a['y'],a.get('p',0))
            if not tr or tr[-1][1]!=p: tr.append((t,p))
def dp(ps):
    if len(ps)<3: return ps
    (x0,y0),(x1,y1)=ps[0][:2],ps[-1][:2]
    L=math.hypot(x1-x0,y1-y0) or 1
    d=[abs((x1-x0)*(y0-p[1])-(x0-p[0])*(y1-y0))/L for p in ps[1:-1]]
    m=max(d);i=d.index(m)+1
    if m<70: return [ps[0],ps[-1]]
    return dp(ps[:i+1])[:-1]+dp(ps[i:])
for t0,t1 in spans:
    ps=[p for t,p in tr if t0<=t<=t1]
    out=dp(ps) if ps else []
    print('%g-%g'%(t0,t1),[[p[0],p[1]] for p in out],'planes',sorted({p[2] for p in ps}))
