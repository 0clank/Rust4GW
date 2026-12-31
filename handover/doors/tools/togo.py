import json,sys
sys.path.insert(0,'C:/Users/PC/AppData/Local/Temp/claude/s/134209224299/scratchpad')
f=sys.argv[1]; t0,t1,st=map(float,sys.argv[2:5]); ids={}; pos={}; last=-99; me=None; names={}; model={}
for l in open(f,encoding='utf8'):
    try:d=json.loads(l)
    except: continue
    t=d['t']/1000; k=d['is']
    if t>t1: break
    if k=='party' and me is None: me=d['members'][0]['agent']
    if k=='seen': model[d['agent']]=(d.get('side'),d.get('model'))
    if k=='name': names[d['agent']]=d['name']
    if k=='places':
        for a in d['all']: pos[a['a']]=(a['x'],a['y'],a.get('p',0),a.get('hp'))
        if t>=t0 and t-last>=st:
            last=t; me_=pos.get(me)
            al=[(names.get(i,model[i][1]),pos[i][:3]) for i in pos if i in model and model[i][0] in('ally','npc','friend') ]
            fo=[(model[i][1],pos[i][:2],pos[i][3]) for i in pos if i in model and model[i][0] in('foe','enemy') and me_ and (pos[i][0]-me_[0])**2+(pos[i][1]-me_[1])**2<2500**2]
            print('%6.1f me %s | %s | foes %s'%(t,me_[:3],al,fo[:6]))
    if t>=t0 and k in('doors','step') : print('%6.1f    %s'%(t,json.dumps(d)[:200]))
    if t>=t0 and k=='message' and d['level']!='debug': print('%6.1f    %s'%(t,d['text'][:160]))
    if t>=t0 and k in ('died','gone'): 
        g=d.get('agents',[d.get('agent')]); print('%6.1f    %s %s'%(t,k,[names.get(i,model.get(i)) for i in g]))
