import json,glob,math,collections,sqlite3,pickle
c=sqlite3.connect('file:repo/world/world.db?mode=ro',uri=True)
name=dict(c.execute('select model,name from seen_foe'))
out=[]
for f in sorted(glob.glob('new/logs/recordings/*.jsonl')):
    side={};lvl={};seen={};pos={};act={};mapt=0;ever=set()
    for l in open(f,encoding='utf8'):
        o=json.loads(l);k=o['is'];t=o['t']
        if k=='map': side.clear();seen.clear();pos.clear();ever.clear();mapt=t;mapid=o.get('id')
        elif k=='seen':
            a=o['agent'];side[a]=o['side'];pos.pop(a,None)
            seen.pop(a,None)
            if o['side']=='foe' and t-mapt>8000: seen[a]=dict(t=t,m=o['model'],l=o['level'],deed=None,near=None,p0=None)
            ever.add(a)
        elif k in('gone','lost'): pass
        elif k=='places':
            for a in o['all']:
                if a.get('x') is None: continue
                i=a['a'];p=(a['x'],a['y']);pos[i]=p
                s=seen.get(i)
                if s:
                    if s['p0'] is None:
                        s['p0']=p
                        d=[math.dist(p,q) for b,q in pos.items() if side.get(b) in('me','hero','henchman')]
                        s['near']=min(d) if d else None
                        s['v0']=a.get('v')
                    elif s['deed'] is None and math.dist(p,s['p0'])>40: s['deed']=('moves',t-s['t'])
        elif k=='told' and o['agent'] in seen and o['id'] in (4,50,60,48):
            s=seen[o['agent']]
            tg=o.get('target')
            who='self' if tg in(None,o['agent']) else side.get(tg,'?')
            d=({4:'attack',50:'attackskill',60:'skill',48:'instant'}[o['id']],o['value'] if o['id']!=4 else None,who)
            if s['deed'] is None or s['deed'][0]=='moves' and 'first' not in s:
                if s['deed'] is None: s['deed']=(d,t-s['t'])
            s.setdefault('first',(d,t-s['t']))
        for i,s in list(seen.items()):
            if s.get('first'): out.append((name.get(s['m'],s['m']),s,f[-60:-6],mapid)); del seen[i]
pickle.dump(out,open('popup.pkl','wb'))
print(len(out))
near=[o for o in out if o[1]['near'] is not None and o[1]['near']<1100 and not o[1].get('v0')]
print(len(near))
by=collections.defaultdict(list)
for n,s,f,m in near: by[n].append(s)
import statistics
for n,v in sorted(by.items(),key=lambda a:-len(a[1])):
    if len(v)<3: continue
    ts=sorted(s['first'][1] for s in v)
    mv=sum(s['deed'][0]=='moves' for s in v)
    print(f"{str(n)[:32]:32} {len(v):3} p10 {ts[len(ts)//10]:6} med {statistics.median(ts):7.0f} p90 {ts[len(ts)*9//10]:6} moved before {mv}", collections.Counter((s['first'][0][0],s['first'][0][2]) for s in v).most_common(3))
