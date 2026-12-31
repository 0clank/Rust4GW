import pickle,collections,statistics as S,sqlite3
R=pickle.load(open('clean.pkl','rb'));c=sqlite3.connect('file:repo/world/world.db?mode=ro',uri=True)
nm={m:(n,p) for m,n,p in c.execute('select model,name,profession from seen_foe')};W=collections.defaultdict(collections.Counter);T=collections.defaultdict(collections.Counter)
for m,me,v,n in c.execute("select seen_foe,measure,value,count from seen_value join seen_stats on id=stats where measure in('weapon','attack_time')"): (W if me=='weapon' else T)[m][v]+=n
out=[]
for m,r in R.items():
    if any((int(float(k))&255) in range(1,15) for k in W[m[0]]) or not T[m[0]]: continue
    h=r['hits']
    if len(h)<6: continue
    cr=sum(x[2]=='critical' for x in h);f=lambda s,k:sorted([x[3] for x in h if x[0] in s and x[2]==k and x[3] is not None]);
    p=cr/len(h);D=[x[4] for x in h if not x[5]]
    sh=lambda v:f"n{len(v):3} med {S.median(v):3.0f} max {v[-1]:3.0f}" if v else ' '*20
    out.append((p,f"{p:5.1%} {cr:3}/{len(h):4} db {r['all']['critical']/max(1,sum(r['all'].values())):5.1%} {str(nm[m[0]][0])[:22]:22} {m[0]} L{m[1]:2} {str(nm[m[0]][1])[:6]:6} shot {sum(x[5] for x in h)/len(h):4.0%} | party {sh(f(('me','hero'),'damage'))} crit {sh(f(('me','hero'),'critical'))} | spirit {sh(f(('spirit',),'damage'))} crit {sh(f(('spirit',),'critical'))}"))
for x in sorted(out): print(x[1])
