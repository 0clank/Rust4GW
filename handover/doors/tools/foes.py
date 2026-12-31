import json,sys,math
f=sys.argv[1]
seen={};pos={};first={};died={};gone={};name={};track={};steps=[]
for l in open(f,encoding='utf8'):
    try:d=json.loads(l)
    except: continue
    t=d['t']/1000;k=d['is']
    if k=='seen': seen.setdefault(d['agent'],d)
    elif k=='name': name[d['agent']]=d['name']
    elif k=='places':
        for a in d['all']:
            i=a['a']; p=(a['x'],a['y'],a.get('p',0)); 
            first.setdefault(i,(t,p)); tr=track.setdefault(i,[])
            if not tr or math.dist(tr[-1][1][:2],p[:2])>150: tr.append((t,p))
    elif k=='died': died.setdefault(d['agent'],t)
    elif k=='doors': steps.append((t,d['closed']))
prev=None
for t,c in steps:
    print('doors %.1f'%t, 'opened',sorted(set(prev or [])-set(c)),'new closed',sorted(set(c)-set(prev or []))); prev=c
print('--- foes')
for i in sorted(first,key=lambda i:first[i][0]):
    s=seen.get(i)
    if not s or s.get('side') not in('foe','enemy'): continue
    tr=track[i]
    print('%4d %5s L%s %-12s %-22s first %6.1f at %s died %s moved %s'%(i,s.get('model'),s.get('level'),s.get('profession'),name.get(i,'')[:22],first[i][0],first[i][1],('%.1f'%died[i]) if i in died else '-', ' '.join('%.0f:%d,%d'%(t,p[0],p[1]) for t,p in tr[1:7])))
