# creatures without a weapon in their hands: plain hits on spirits and minions, whose armor is known better, with what item they have
import json,glob,collections,sys,sqlite3,pickle
c=sqlite3.connect('file:repo/world/world.db?mode=ro',uri=True);nm=dict(c.execute('select model,name from seen_foe'));prof=dict(c.execute('select model,profession from seen_foe'))
R=collections.defaultdict(lambda:dict(items=collections.Counter(),hits=collections.defaultdict(list),crit=0,n=0))
for f in sorted(glob.glob('recs/*.jsonl')+['w/rec/cliff.jsonl']):
    mod={};last={};side={};lev={};most={};hard=None
    for l in open(f,encoding='utf8'):
        o=json.loads(l);k=o['is']
        if k=='seen':
            a=o['agent'];side[a]=o['side'];lev[a]=(o['model'],o['level']);last.pop(a,None)
            if o['side']=='foe': mod[a]=(o['model'],o['level'])
            else: mod.pop(a,None)
        elif k=='foe_holds' and o['agent'] in mod:
            it=o['items'];R[mod[o['agent']]]['items']['; '.join(f"{i['kind']}:{i['mods']}" for i in it if i['kind'] not in(24,)) or 'NOTHING']+=1
        elif k=='told' and o['agent'] in mod and o.get('name') in('attack_started','skill_started','attack_skill_started','instant_skill'): last[o['agent']]=(o['t']-o.get('ago',0),o['name'])
        elif k=='hit' and o.get('by') in mod and o.get('name') in('damage','critical'):
            la=last.get(o['by']);t=o['t']-o.get('ago',0)
            if la and la[1]=='attack_started' and t-la[0]<4000:
                r=R[mod[o['by']]];r['n']+=1;r['crit']+=o['name']=='critical'
                if o.get('points') is not None: r['hits'][side.get(o['agent'])].append((-o['points'],o['name'][0],lev.get(o['agent'])))
pickle.dump({k:dict(v,hits=dict(v['hits'])) for k,v in R.items()},open('claws2.pkl','wb'))
for m,r in sorted(R.items(),key=lambda x:x[1]['crit']/max(1,x[1]['n'])):
    its=r['items']
    if r['n']<8 or not its: continue
    held=any(x.split(':')[0] in('2','5','15','22','26','27','32','35','36') and 'A8A4' not in x and '88A4' not in x for i in its for x in i.split('; '))
    sp=[x for x,q,l in r['hits'].get('spirit',[]) if q=='d'];mi=[x for x,q,l in r['hits'].get('minion',[]) if q=='d'];pa=[x for s in('me','hero') for x,q,l in r['hits'].get(s,[]) if q=='d']
    av=lambda v:f"{sum(v)/len(v):4.0f} n{len(v):3}" if v else '   -     '
    if not held: print(f"{(nm.get(m[0]) or '?')[:24]:24} {m[1]:2} {(prof.get(m[0]) or '?')[:6]:6} {r['crit']:3}/{r['n']:3} {r['crit']/r['n']:5.1%} spirits {av(sp)} minions {av(mi)} party {av(pa)} {its.most_common(2)}"[:330])
