# skills that a foe began by the messages, against those that the recording saw being cast
import json,glob,collections,sqlite3
c=sqlite3.connect('file:repo/world/world.db?mode=ro',uri=True);nm=dict(c.execute('select model,name from seen_foe'));gs=dict(c.execute('select id,name from game_skill'))
S=collections.Counter();Q=collections.Counter();MAPS=collections.defaultdict(set)
for f in sorted(glob.glob('recs/*.jsonl')):
    mod={};map_=None
    for l in open(f,encoding='utf8'):
        if '"is":"seen"' in l:
            o=json.loads(l);mod.pop(o['agent'],None)
            if o['side']=='foe': mod[o['agent']]=o['model']
        elif '"is":"map"' in l: map_=json.loads(l)['name']
        elif '"is":"casts"' in l or 'skill_started"' in l or 'instant_skill' in l:
            o=json.loads(l)
            if o['agent'] not in mod: continue
            m=mod[o['agent']]
            if o['is']=='casts': S[m,o['skill']]+=1
            elif o['is']=='told': Q[m,int(o['value'])]+=1;MAPS[m,int(o['value'])].add(map_)
n=0
for (m,s),q in sorted(Q.items(),key=lambda x:-x[1]):
    if S[m,s]==0: n+=1;print(q,nm.get(m),m,gs.get(s,s),sorted(MAPS[m,s])[:3])
print(n);print('casts',sum(S.values()),'told',sum(Q.values()))
