import json,collections,math,sys
seen={};pos={};on={};mem={}
P=[];T=collections.Counter();spd=collections.defaultdict(list);begin=[]
party=[]
for l in open('rec/cliff.jsonl',encoding='utf8'):
    o=json.loads(l);k=o['is'];t=o['t']
    if k=='party' and o['members']: mem={m['member']:m['agent'] for m in o['members']}
    if k=='seen': seen[o['agent']]=o
    if k=='places':
        for a in o['all']:
            pos[a['a']]=(a.get('x'),a.get('y'),t,a.get('p'),a.get('v'))
            for m,ag in mem.items():
                if ag==a['a'] and a.get('v'): spd[bool(on.get(m))].append(a['v'])
    if k=='effect' and o.get('name')=='Icy Ground':
        m=o['member'];p=pos.get(mem.get(m))
        T[o['on'],o.get('lasts')]+=1
        if o['on'] and p and t-p[2]<400: begin.append((t,m,p[0],p[1],p[3],p[4]))
        on[m]=o['on']
print(T);print(len(begin))
cells=collections.Counter((round(x/500)*500,round(y/500)*500) for t,m,x,y,p,v in begin)
print(cells.most_common(60))
print('speeds with',collections.Counter(spd[True]).most_common(12));print('without',collections.Counter(spd[False]).most_common(12))
gap=collections.defaultdict(list);last={}
for t,m,*_ in begin:
    if m in last: gap[m].append(t-last[m])
    last[m]=t
print('gaps',sorted(x for g in gap.values() for x in g)[:60:4])
json.dump(begin,open('icy.json','w'))
