# weapon hits only: one hit for each attack, on its target, when its projectile or its blow arrives, with no skill of the same foe in between
import json,glob,collections,sys,sqlite3,pickle,math
c=sqlite3.connect('file:repo/world/world.db?mode=ro',uri=True);nm=dict(c.execute('select model,name from seen_foe'));prof=dict(c.execute('select model,profession from seen_foe'))
R=collections.defaultdict(lambda:dict(hits=[],delay=[],items=collections.Counter(),proj=0,starts=0,all=collections.Counter()))
for f in sorted(glob.glob('recs/*.jsonl')+['w/rec/cliff.jsonl']):
    mod={};lev={};side={};pos={};st={};pr={};sk={}
    for l in open(f,encoding='utf8'):
        o=json.loads(l);k=o['is'];t=o['t']-o.get('ago',0)
        if k=='seen':
            a=o['agent'];side[a]=o['side'];lev[a]=(o['model'],o['level'])
            for d in(st,pr,sk): d.pop(a,None)
            if o['side']=='foe': mod[a]=(o['model'],o['level'])
            else: mod.pop(a,None)
        elif k=='places':
            for p in o['all']: pos[p['a']]=(p['x'],p['y'])
        elif k=='foe_holds' and o['agent'] in mod: R[mod[o['agent']]]['items']['; '.join(f"{i['kind']}:{i['mods']}" for i in o['items']) or 'NOTHING']+=1
        elif k=='told' and o['agent'] in mod:
            a=o['agent'];n=o.get('name')
            if n=='attack_started': st[a]=(t,o.get('target'));pr.pop(a,None);R[mod[a]]['starts']+=1;sk.pop(a,None)
            elif n in('skill_started','attack_skill_started','instant_skill','skill_finished','attack_stopped'): sk[a]=t
        elif k=='projectile' and o['agent'] in mod:
            a=o['agent']
            if o['attack'] and a in st: pr[a]=t;R[mod[a]]['proj']+=1
        elif k=='hit' and o.get('by') in mod and o.get('name') in('damage','critical'):
            b=o['by'];a=o['agent'];r=R[mod[b]];r['all'][o['name']]+=1
            if b not in st or st[b][1]!=a or b in sk and sk[b]>st[b][0]: continue
            d=math.dist(pos.get(a,(0,0)),pos.get(b,(0,0)))
            if b in pr: dt=t-pr[b];ok=abs(dt-d/1800*1000)<250 or abs(dt-d/1200*1000)<250
            else: dt=t-st[b][0];ok=dt<1600
            if not ok: continue
            r['hits'].append((side.get(a),lev.get(a),o['name'],-o['points'] if o.get('points') is not None else None,dt,b in pr,o.get('part')));del st[b]
pickle.dump({k:dict(v) for k,v in R.items()},open('clean.pkl','wb'))
