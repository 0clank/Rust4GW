import pickle,statistics as S,sqlite3
R=pickle.load(open('clean3.pkl','rb'));c=sqlite3.connect('file:repo/world/world.db?mode=ro',uri=True);nm=dict(c.execute('select model,name from seen_foe'))
rows=[]
for m,h in R.items():
    h=[i for i in h if 'cliff.jsonl' not in i[0]];n=len(h);cr=sum(i[3]=='c' for i in h)
    if n<8 or cr/n>.14: continue
    q=[]
    for since in(0,2500):
        v=sorted(round(i[4]*2**(((6 if i[1]=='spirit' else 3)*i[2]-60)/40)) for i in h if i[1] in('spirit','minion') and i[3]=='d' and i[6]>=since)
        q.append(f"n{len(v):3} median {S.median(v) if v else 0:4.0f} mean {S.mean(v) if v else 0:4.0f} {v[::max(1,len(v)//12)]}")
    print(f"{str(nm.get(m[0]))[:22]:22} L{m[1]} {cr}/{n} {q[0]}  ||  {q[1]}")
