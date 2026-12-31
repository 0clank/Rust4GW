import json,collections,statistics as st,sys
def rec():
    mod={};key={};came={};died={};n=0;use=collections.defaultdict(list)
    for l in open('rec/cliff.jsonl',encoding='utf8'):
        o=json.loads(l);k=o['is'];t=o['t'];a=o.get('agent')
        if k=='seen': n+=1;key[a]=(a,n);mod[key[a]]=o['model']
        x=key.get(a)
        if mod.get(x)!=6540: continue
        if k=='told' and o.get('id')==66 and x not in came: came[x]=t-o['ago']
        if k=='told' and o.get('name') in('skill_started','attack_started','instant_skill'): use[x].append((t-o['ago'],o['name'],o.get('value')))
        if k=='died': died.setdefault(x,t)
    F=[];L=[];N=[]
    for x in mod:
        if mod[x]==6540 and x in came:
            u=[(round((t-came[x])/1000,1),b,c) for t,b,c in use[x] if t>=came[x]]
            print(x,'lives',round((died.get(x,0)-came[x])/1000,1),u[:6])
            if u:F.append(u[0][0])
            N.append(len(u));L.append((died[x]-came[x])/1000 if x in died else None)
    print('first',sorted(F),'lives',L,'uses',N)
rec()
def sim(p):
    mod={};came={};died={};use=collections.defaultdict(list)
    for l in open(p,encoding='utf8'):
        o=json.loads(l);k=o['is'];t=o['t']
        if k=='seen' and o['model']==6540: mod[o['agent']]=1;came.setdefault(o['agent'],t)
        if k=='died' and o.get('agent') in mod: died.setdefault(o['agent'],t)
        if o.get('by') in mod and k not in('hit','hurt','damage') and 'skill' in o: use[o['by']].append((t,k,o['name']))
    return mod,came,died,use
m,c,d,u=sim('N/Cliff/20.jsonl')
for a in m: print(a,'came',c[a],'lives',round((d.get(a,0)-c[a])/1000,1),[(round((t-c[a])/1000,1),k,n) for t,k,n in u[a]][:7])
