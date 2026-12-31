import sqlite3,collections,pickle
c=sqlite3.connect('file:repo/world/world.db?mode=ro',uri=True)
R=pickle.load(open('claws2.pkl','rb'))
V=collections.defaultdict(lambda:collections.defaultdict(collections.Counter));A={}
for sid,m,mp,h,l in c.execute('select id,seen_foe,map,hard,level from seen_stats'):
    A[sid]=(m,l)
for s,me,v,n in c.execute('select stats,measure,value,count from seen_value'): V[A[s]][me][v]+=n
nm={m:(n,p) for m,n,p in c.execute('select model,name,profession from seen_foe')}
rows=[]
allm=collections.defaultdict(collections.Counter)
for (m,l),x in V.items(): allm[m]+=x['attacks']
for (m,l),x in V.items():
    w=x['weapon'];armed=any((int(float(k))&255) in range(1,15) for k in w)
    if armed or not x['attack_time']: continue
    a=allm[m];n=a['hit']+a['critical']
    r=R.get((m,l))
    if n<20: continue
    p=a['critical']/n
    H=r['hits'] if r else {}
    f=lambda s:' '.join(f'{q}{"c" if k=="c" else ""}x{z}' for (q,k),z in collections.Counter((q,k) for q,k,_ in H.get(s,[])).most_common(9))
    rows.append((p,f"{p:5.1%} of {n:4} {str(nm[m][0])[:22]:22} {m} L{l:2} {str(nm[m][1])[:6]:6} time {dict(x['attack_time'].most_common(1))} weapon {dict(w)} plain {r['crit'] if r else 0}/{r['n'] if r else 0} | item {list(r['items'])[:1] if r else ''} | SP {f('spirit')} | PLAYER {f('me')} | HERO {f('hero')}"))
for r in sorted(rows): print(r[1])
