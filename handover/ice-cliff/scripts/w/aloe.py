import json,math,collections,sys
# when an Aloe is first seen: how far it is from the nearest of ours, and how far when it first uses a skill
pos={};seen={};first={};act={};side={}
out=[]
def near(a):
    p=pos.get(a)
    if not p: return None
    d=[math.dist(p,q) for b,q in pos.items() if side.get(b) in('me','hero','spirit','minion')]
    return round(min(d)) if d else None
for l in open('rec/cliff.jsonl',encoding='utf8'):
    o=json.loads(l);k=o['is'];t=o['t']
    if k=='seen':
        side[o['agent']]=o['side'];seen[o['agent']]=o
        if o['model']==6540: first[o['agent']]=t
    if k=='places':
        for a in o['all']:
            if a.get('x') is not None: pos[a['a']]=(a['x'],a['y'])
        for a,t0 in list(first.items()):
            if a in pos and a not in act: act[a]=(t0,near(a))
    if k=='told' and seen.get(o.get('agent'),{}).get('model')==6540: out.append((t,o['agent'],o.get('what'),o.get('value'),near(o['agent'])))
for a,v in act.items(): print('seen',a,v)
for r in out[:60]: print(r)
