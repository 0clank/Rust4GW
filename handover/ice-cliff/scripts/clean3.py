# as clean.py, with the time since the last skill of that foe ended, and sizes on everybody
import json,glob,collections,pickle,math
R=collections.defaultdict(list)
for f in sorted(glob.glob('recs/*.jsonl')+['w/rec/cliff.jsonl']):
    mod={};lev={};side={};st={};sk={};end={};seen=0
    for l in open(f,encoding='utf8'):
        o=json.loads(l);k=o['is'];t=o['t']-o.get('ago',0)
        if k=='seen':
            a=o['agent'];side[a]=o['side'];lev[a]=(o['model'],o['level'])
            for d in(st,sk,end): d.pop(a,None)
            if o['side']=='foe': mod[a]=(o['model'],o['level'])
            else: mod.pop(a,None)
        elif k=='casts' and o['agent'] in mod: end[o['agent']]=max(end.get(o['agent'],0),o['t'])
        elif k=='told' and o['agent'] in mod:
            a=o['agent'];n=o.get('name')
            if n=='attack_started': st[a]=(t,o.get('target'))
            elif n in('skill_started','attack_skill_started','instant_skill','skill_finished','attack_stopped','attack_skill_finished'): st.pop(a,None);end[a]=t
        elif k=='hit' and o.get('by') in mod and o.get('name') in('damage','critical'):
            b=o['by'];a=o['agent']
            if b not in st or st[b][1]!=a: continue
            L=lev.get(a,(0,20))[1] or 20
            pts=-o['points'] if o.get('points') is not None else -o['part']*(30*L if side.get(a)=='spirit' else (80+20*L))
            R[mod[b]].append((f[-60:],side.get(a),L,o['name'][0],round(pts),t-st[b][0],st[b][0]-end.get(b,-99999)));del st[b]
pickle.dump(dict(R),open('clean3.pkl','wb'))
