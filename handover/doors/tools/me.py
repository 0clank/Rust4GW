import json,sys,math
f=sys.argv[1]; t0,t1,st=map(float,sys.argv[2:5]); 
pos={};me=None;name={};model={};side={};last=-9;dead=set()
for l in open(f,encoding='utf8'):
    try:d=json.loads(l)
    except: continue
    t=d['t']/1000;k=d['is']
    if t>t1: break
    if k=='party': me=[m['agent'] for m in d['members']]
    if k=='map': pos={};side={}
    if k=='seen': side[d['agent']]=d['side'];model[d['agent']]=d.get('model');dead.discard(d['agent'])
    if k=='name': name[d['agent']]=d['name']
    if k=='died': dead.add(d['agent'])
    if k=='revived': dead.discard(d['agent'])
    if k=='gone':
        for a in d['agents']: side.pop(a,None)
    if k=='places':
        for a in d['all']: pos[a['a']]=(a['x'],a['y'],a.get('p',0),a.get('hp'))
        if t>=t0 and t-last>=st:
            last=t
            p=pos.get(me[0])
            foes=sorted((round(math.dist(p[:2],pos[a][:2])),model[a],pos[a][:2]) for a in side if side[a]=='foe' and a not in dead and a in pos)
            togo=[(name.get(a),pos[a][:3]) for a in pos if a in side and name.get(a) in('Master Togo','Mhenlo')]
            print('%.1f me %s heroes %s | %s | foes %s'%(t,p[:3],[pos[a][:2] for a in me[1:3] if a in pos],togo,foes[:3]))
    if t>=t0 and k in('message','doors','step'): print('   %.1f'%t,(d.get('text') or json.dumps(d))[:230])
    if t>=t0 and k=='target': print('   %.1f target %s %s'%(t,d['agent'],model.get(d['agent'])))
