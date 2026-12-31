import json,math,collections
D={6540:'Aloe',6487:'Wurm',6539:'Pinesoul',6529:'Elemental',2584:'Imp',5895:'Wolf',6530:'Wisp',6528:'Avalanche'}
pos={};mod={};side={};C=collections.Counter();firsthurt={};R=collections.defaultdict(list)
for l in open('rec/cliff.jsonl',encoding='utf8'):
    o=json.loads(l);k=o['is'];t=o['t']
    if k=='seen': side[o['agent']]=o['side'];mod[o['agent']]=o['model'];firsthurt.pop(o['agent'],None)
    if k=='places':
        for a in o['all']:
            if a.get('x') is not None: pos[a['a']]=(a['x'],a['y'])
    if k=='told' and mod.get(o['agent']) in D and o.get('value')==26: C[D[mod[o['agent']]],o['name'],o.get('id')]+=1
    if k=='told' and mod.get(o['agent'])==6540 and t in (59009,236284,236943,238478): print({x:y for x,y in o.items()})
    if k in('hit','damage','hurt') or 'by' in o and 'on' in o:
        pass
print(C)
