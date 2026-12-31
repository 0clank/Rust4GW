import pickle,sys,statistics as st
K,P,SK,nm,prof=pickle.load(open(sys.argv[1],'rb'))
rows=[]
for m,C in K.items():
    n=C['all damage']+C['all critical'];pn=C['plain damage']+C['plain critical'];an=C['askill damage']+C['askill critical']
    if n<20: continue
    f=lambda a,b:f'{a/max(1,b):5.1%}'
    sp=P.get((m,'spirit','damage'),[]);pa=[x for s in('me','hero') for x in P.get((m,s,'damage'),[])]
    old=C['all critical']/n>.045; new=C['plain critical']/pn>.045 if pn>=20 else None
    rows.append((C['weapon']>C['bare'],old!=new and new is not None,m,f"{(nm.get(m[0]) or '?')[:24]:24} {m[1]:2} {(prof.get(m[0]) or '?')[:6]:6} {'held' if C['weapon']>C['bare'] else 'bare' if C['bare'] else '?':4} all {n:5} {f(C['all critical'],n)} | plain {pn:5} {f(C['plain critical'],pn)} | askill {an:4} {f(C['askill critical'],an)} | starts {C['attack_started']:5} | on party {st.mean(pa) if pa else 0:5.0f} n{len(pa):4} spirits {st.mean(sp) if sp else 0:5.0f} n{len(sp):4} {'OLD '+str(old)+' NEW '+str(new) if old!=new else ''}"))
for r in sorted(rows,key=lambda r:(r[0],-r[1],r[3])): print(r[3])
