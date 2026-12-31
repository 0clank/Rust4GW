import json,glob,collections,sqlite3
c=sqlite3.connect('file:repo/world/world.db?mode=ro',uri=True);nm=dict(c.execute('select model,name from seen_foe'));gs=dict(c.execute('select id,name from game_skill'));ss=collections.Counter()
try:
    for m,s,n in c.execute('select seen_foe,skill,times from seen_skill join seen_stats on id=stats'): ss[m,s]+=n
except Exception as e: print(e,c.execute("select sql from sqlite_master where name='seen_skill'").fetchone())
S=collections.Counter();I=collections.Counter();Q=collections.Counter();U=collections.Counter()
for f in sorted(glob.glob('recs/*.jsonl')):
    mod={};last={}
    for l in open(f,encoding='utf8'):
        if '"is":"seen"' in l:
            o=json.loads(l);mod.pop(o['agent'],None)
            if o['side']=='foe': mod[o['agent']]=o['model']
        elif '"is":"casts"' in l or 'skill_started"' in l or 'instant_skill' in l:
            o=json.loads(l);a=o['agent']
            if a not in mod: continue
            m=mod[a]
            if o['is']=='casts': S[m,o['skill']]+=1;s=o['skill']
            else: s=int(o['value']);(I if o['name']=='instant_skill' else Q)[m,s]+=1
            if o['t']-last.get((a,s),-9999)>=500: U[m,s]+=1
            last[a,s]=o['t']
print('begun by message',sum(Q.values()),'casts',sum(S.values()),'instant',sum(I.values()),'together without doubles',sum(U.values()),'in the database',sum(ss.values()))
new=[k for k in Q if not S[k] and not I[k]];print('new pairs',len(new),'uses',sum(Q[k] for k in new))
for k in sorted(new,key=lambda k:-Q[k]): print(Q[k],nm.get(k[0]),k[0],gs.get(k[1],k[1]),'db',ss[k])
tot=collections.Counter()
for k in Q:
    if S[k] and U[k]>1.3*max(1,ss[k]) and U[k]-ss[k]>=5: print('more',nm.get(k[0]),gs.get(k[1]),'db',ss[k],'together',U[k],'casts',S[k],'begun',Q[k])
