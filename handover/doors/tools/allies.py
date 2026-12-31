import json,sys,math,collections
f=sys.argv[1]
seen={};name={};track={};died={};sk=collections.defaultdict(collections.Counter);goals=[];st={}
for l in open(f,encoding='utf8'):
    try:d=json.loads(l)
    except: continue
    t=d['t']/1000;k=d['is']
    if k=='seen': seen.setdefault(d['agent'],[]).append((t,d))
    elif k=='name': name[d['agent']]=d['name']
    elif k=='casts': sk[d['agent']][d['name']]+=1
    elif k=='stats': st.setdefault(d['agent'],d)
    elif k=='died': died.setdefault(d['agent'],[]).append(t)
    elif k=='places':
        for a in d['all']:
            i=a['a'];p=(a['x'],a['y'],a.get('p',0));tr=track.setdefault(i,[])
            if not tr or math.dist(tr[-1][1][:2],p[:2])>120: tr.append((t,p))
for i in sorted(track,key=lambda i:track[i][0][0]):
    s=seen.get(i)
    if not s: continue
    s=s[0][1]
    if s['side'] in('me','foe','enemy','party','hero') : continue
    if len(sys.argv)>2 and str(i) not in sys.argv[2:]: continue
    tr=track[i]
    print(i,s['side'],s.get('model'),'L%s'%s.get('level'),s.get('profession'),name.get(i),'died',died.get(i),'health',st.get(i,{}).get('max_health'),dict(sk[i]))
    print('    ',' '.join('%.1f:%d,%d%s'%(t,p[0],p[1],'/%d'%p[2] if p[2] else '') for t,p in (tr if len(sys.argv)>2 else tr[:5])))
