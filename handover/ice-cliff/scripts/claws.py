# by kind of foe: hits as the database counts them, against hits of plain attacks and attack skills only
import json,glob,collections,sys,sqlite3,pickle,os
D=sys.argv[1]
c=sqlite3.connect('file:'+sys.argv[2]+'?mode=ro',uri=True)
nm=dict(c.execute('select model,name from seen_foe'));prof=dict(c.execute('select model,profession from seen_foe'))
K=collections.defaultdict(collections.Counter);P=collections.defaultdict(list);SK=collections.defaultdict(collections.Counter)
for f in sorted(glob.glob(D+'/*.jsonl')):
    mod={};last={};side={};me=None
    for l in open(f,encoding='utf8'):
        o=json.loads(l);k=o['is']
        if k=='seen':
            a=o['agent'];side[a]=o['side']
            if o['side']=='foe': mod[a]=(o['model'],o['level']);last.pop(a,None)
            else: mod.pop(a,None)
            if o['side']=='me': me=a
        elif k=='foe_holds' and o['agent'] in mod: K[mod[o['agent']]]['weapon' if o.get('weapon') else 'bare']+=1
        elif k=='told':
            n=o.get('name');a=o['agent']
            if a in mod and n in('attack_started','skill_started','attack_skill_started','instant_skill'):
                last[a]=(o['t']-o.get('ago',0),n,o.get('value'))
                K[mod[a]][n]+=1
        elif k=='hit' and o.get('by') in mod and o.get('name') in('damage','critical'):
            m=mod[o['by']];C=K[m];C['all '+o['name']]+=1
            la=last.get(o['by']);t=o['t']-o.get('ago',0)
            what='none' if not la or t-la[0]>4000 else {'attack_started':'plain','attack_skill_started':'askill'}.get(la[1],'skill')
            C[what+' '+o['name']]+=1
            if what=='plain' and o.get('points') is not None: P[m,side.get(o['agent']),o['name']].append(-o['points'])
            if what in('skill','none'): SK[m][int(la[2]) if la and what=='skill' else 0]+=1
pickle.dump((dict(K),dict(P),{k:dict(v) for k,v in SK.items()},nm,prof),open(sys.argv[3],'wb'))
print(len(K))
