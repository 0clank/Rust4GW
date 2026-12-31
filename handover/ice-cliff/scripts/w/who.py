import json,collections,sqlite3
D=sqlite3.connect('file:C:/Users/PC/Projects/Rust4GW/world/world.db?mode=ro',uri=True);nm=dict(D.execute('select model,name from seen_foe'))
seen={};first={};died=collections.defaultdict(list);last=[];van=[]
C=collections.Counter()
for l in open('rec/cliff.jsonl',encoding='utf8'):
    o=json.loads(l);k=o['is']
    if k=='seen': seen[o['agent']]=o;first.setdefault((o['agent'],o['model']),(o['t'],o['side']));C[o['side'],o['model']]+=1
    if k=='died': died[o['agent'],seen[o['agent']]['model'],seen[o['agent']]['side']].append(o['t'])
    if k=='vanquish': van.append((o['t'],o['killed'],o['left']))
print(C)
dd=collections.Counter();agents=collections.defaultdict(set)
for (a,m,s),ts in died.items():
    dd[s,m,nm.get(m)]+=len(ts);agents[s,m].add(a)
print('died');[print(' ',k,v,len(agents[k[0],k[1]])) for k,v in sorted(dd.items(),key=str)]
tot=sum(len(v) for (s,m),v in agents.items() if s=='foe');print('foe agents dead',tot)
print(van[:12],van[-5:])
# matching kills vs deaths
ds=sorted((t,m,a) for (a,m,s),ts in died.items() if s=='foe' for t in ts)
prev=0;i=0
for t,k,le in van:
    if k>prev:
        n=[x for x in ds if t-2500<=x[0]<=t+500]
    prev=k
D2=dict(D.execute("select foe.name,1 from foe"))
