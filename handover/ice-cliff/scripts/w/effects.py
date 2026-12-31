import json,collections,sqlite3
D=sqlite3.connect('file:C:/Users/PC/Projects/Rust4GW/world/world.db?mode=ro',uri=True);nm=dict(D.execute('select model,name from seen_foe'));sk=dict(D.execute('select id,name from game_skill'))
seen={};E=collections.Counter();TI=collections.Counter();casts=collections.Counter();told=collections.Counter()
for l in open('rec/cliff.jsonl',encoding='utf8'):
    o=json.loads(l);k=o['is']
    if k=='seen': seen[o['agent']]=o
    if k=='effect' and o.get('agent') is not None:
        E[(o.get('name') or o.get('skill')),seen.get(o['agent'],{}).get('side'),o.get('begins',o.get('what'))]+=1
        if len(TI)<3: print(o)
        TI[k]+=1
    if k=='told' and 'skill' in str(o.get('name')) and seen.get(o.get('agent'),{}).get('side')=='foe':
        v=o.get('value'); told[nm.get(seen[o['agent']]['model'],seen[o['agent']]['model']),sk.get(int(v),v) if v else None,o['name']]+=1
print(sorted(E.items(),key=lambda x:-x[1])[:90])
for k,v in sorted(told.items(),key=str):
    if k[2] in('skill_started','attack_skill_started','instant_skill'): print(k,v)
