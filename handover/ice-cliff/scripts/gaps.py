import json,glob,collections
G=collections.Counter();N=0;alone=collections.Counter();ex=[]
for f in sorted(glob.glob('recs/*.jsonl')):
    beg=collections.defaultdict(list);cas=collections.defaultdict(list);foe=set();told=0
    for l in open(f,encoding='utf8'):
        if '"is":"seen"' in l:
            o=json.loads(l);foe.discard(o['agent'])
            if o['side']=='foe': foe.add(o['agent'])
        elif '"is":"casts"' in l or 'skill_started"' in l or 'instant_skill' in l:
            o=json.loads(l)
            if o['agent'] not in foe: continue
            if o['is']=='casts': cas[o['agent'],o['skill']].append(o['t'])
            else: beg[o['agent'],int(o['value'])].append(o['t']);told+=1
    n=0
    for k,v in cas.items():
        for t in v:
            b=[t-x for x in beg.get(k,[]) if -400<=t-x<6000]
            if b: G[min(b,key=abs)//250*250]+=1
            else: n+=1
    alone[f[-60:],told>0]+=n
print(sorted(G.items()))
for k,v in alone.items():
    if v: print(v,k)
