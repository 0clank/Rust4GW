import pickle,sys,collections,sqlite3
R=pickle.load(open('clean3.pkl','rb'));c=sqlite3.connect('file:repo/world/world.db?mode=ro',uri=True);nm={m:(n,p) for m,n,p in c.execute('select model,name,profession from seen_foe')}
W=collections.defaultdict(collections.Counter)
for m,v,n in c.execute("select seen_foe,value,count from seen_value join seen_stats on id=stats where measure='weapon'"): W[m][v]+=n
out=[]
for m,h in R.items():
    if any((int(float(k))&255) in range(1,15) for k in W[m[0]]) or len(h)<8: continue
    q=[]
    for lim,since in((1600,0),(1600,2500),(1600,5000)):
        x=[i for i in h if i[5]<lim and i[6]>=since];cr=sum(i[3]=='c' for i in x);q.append(f"{cr:3}/{len(x):3} {cr/max(1,len(x)):4.0%}")
    x=[i for i in h if i[5]<1600 and i[6]>=2500];g=lambda s:' '.join(f'{p}{"c" if k=="c" else ""}' for p,k in sorted(((i[4],i[3]) for i in x if i[1] in s and i[4]>0),reverse=True)[:14])
    out.append((sum(i[3]=='c' for i in x)/max(1,len(x)),f"{str(nm.get(m[0],('?','?'))[0])[:20]:20} {m[0]} L{m[1]:2} {str(nm.get(m[0],('?','?'))[1])[:4]} {' | '.join(q)} | party {g(('me','hero'))} | sp {g(('spirit',))} | min {g(('minion',))}"))
for o in sorted(out): print(o[1])
