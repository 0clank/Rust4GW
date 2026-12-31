import json,sys,math
f=sys.argv[1]; t0,t1,st=map(float,sys.argv[2:5]); togo=int(sys.argv[5]) if len(sys.argv)>5 else None; others=[int(x) for x in sys.argv[6:]]
last=-99
for l in open(f,encoding='utf8'):
    d=json.loads(l); t=d['t']/1000
    if t<t0: continue
    if t>t1: break
    if d['is']=='places' and t-last>=st:
        last=t; p={a['a']:a for a in d['all']}
        def s(i):
            a=p.get(i); return '-' if a is None else '(%d,%d,%d) %d/%d'%(a['x'],a['y'],a['p'],a['h'],a['mh'])
        print('%.1f'%t,'me',s(1),'h2',s(2),'togo',s(togo) if togo else '',' '.join('%d %s'%(o,s(o)) for o in others))
