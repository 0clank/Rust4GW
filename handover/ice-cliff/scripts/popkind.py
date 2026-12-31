import pickle,sqlite3,collections,statistics
c=sqlite3.connect('file:new/world/world.db?mode=ro',uri=True)
kind=dict(c.execute('select seen_foe.model,creature from seen_foe left join foe on foe.id=seen_foe.foe'))
own=set()
out=pickle.load(open('popup.pkl','rb'))
near=[o for o in out if o[1]['near'] is not None and o[1]['near']<1100 and not o[1].get('v0')]
by=collections.defaultdict(list)
for n,s,f,m in near:
    if s['m'] in kind: by[kind[s['m']]].append((s['first'][1],s['first'][0][2]=='self',n,s))
for k,v in sorted(by.items(),key=lambda a:-len(a[1])):
    ts=sorted(x[0] for x in v if x[0]>1000);
    if not ts: continue
    ot=sorted(x[0] for x in v if x[0]>1000 and x[3]['first'][0][2] not in('self','foe'))
    q=lambda t,p:t[int(len(t)*p)] if t else None
    print(f"{str(k):14}{len(v):4} all: min {ts[0]} p5 {q(ts,.05)} p10 {q(ts,.1)} p25 {q(ts,.25)} med {q(ts,.5)} | on the party {len(ot)}: p10 {q(ot,.1)} p25 {q(ot,.25)} med {q(ot,.5)} p75 {q(ot,.75)} |", collections.Counter(x[2] for x in v).most_common(5))
