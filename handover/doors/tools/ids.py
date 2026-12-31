import json,sys
f=sys.argv[1];t0,t1,step=map(float,sys.argv[2:5]);ids=[int(x) for x in sys.argv[5:]]
pos={};nxt=t0
for l in open(f,encoding='utf8'):
    try:d=json.loads(l)
    except: continue
    t=d['t']/1000;k=d['is']
    if t>t1: break
    if k=='places':
        for a in d['all']: pos[a['a']]=(a['x'],a['y'],a.get('p',0))
        if t>=nxt:
            print('%.1f'%t,' | '.join('%d %s'%(i,pos.get(i)) for i in ids)); nxt=t+step
    elif k in('died',) and t>=t0: print('   %.1f died %s'%(t,d['agent']))
    elif k in('doors','message','dialog','text','says','cinematic') and t>=t0: print('   %.1f %s'%(t,json.dumps(d)[:200]))
