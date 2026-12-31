import sys;sys.path[:0]=['w','w/an'];import lib,collections,sqlite3
c=sqlite3.connect('file:repo/world/world.db?mode=ro',uri=True);nm=dict(c.execute('select model,name from seen_foe'))
r=lib.rec('w/rec/cliff.jsonl')
for kind in('Frozen Elemental','Stonewolf','Mandragor Scavenger','Mystic Mandragor','Ice Imp'):
    st={};out=collections.defaultdict(list);sk={}
    for t,k,b,a,v,n in r.ev:
        if r.side.get(b)!='foe' or nm.get(r.model[b])!=kind: continue
        if k=='attack_started': st[b]=(t,a);sk.pop(b,None)
        elif k in('skill_started','attack_skill_started','instant_skill','casts'): sk[b]=t
        elif k=='hit' and b in st and st[b][1] in(a,None) and t-st[b][0]<1600 and b not in sk: out[r.side[a],r.model[a],r.level[a]].append((round(v),n[0],t-st[b][0]));st.pop(b)
    print('==',kind)
    for k,v in sorted(out.items(),key=lambda x:str(x[0])): print('  ',k,' '.join(f'{a}{"" if n=="d" else n}' for a,n,d in sorted(v)),'| delay',sorted({d//100 for _,_,d in v}))
