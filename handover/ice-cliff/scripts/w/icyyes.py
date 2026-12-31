# for every member that stood still for 2.4 s: did it get Icy Ground then or not
import json,collections,sqlite3,zlib,struct,pickle
c=sqlite3.connect('file:../repo/world/ground.db?mode=ro',uri=True)
f,=c.execute('select landscape from map_place where map=499').fetchone()
w,s,e,n,cols,t=c.execute('select west,south,east,north,columns,terrain from landscape where file=?',(f,)).fetchone()
raw=zlib.decompress(t); nums=struct.unpack('<%dh'%(len(raw)//2),raw)
rows=[]
for i in range(0,len(nums),cols):
    a=0;r=[]
    for d in nums[i:i+cols]: a+=d; r.append(a)
    rows.append(r)
def h(x,y):
    fx=(x-w)/192; fy=(n-y)/192; i=int(fx); j=int(fy); u=fx-i; v=fy-j
    a=rows[j][i];b=rows[j][i+1];p=rows[j+1][i];q=rows[j+1][i+1]
    return a*(1-u)*(1-v)+b*u*(1-v)+p*(1-u)*v+q*u*v
if __name__=='__main__':
    mem={};pos={};still={};got=collections.defaultdict(list);out=[]
    dead=set()
    for l in open('rec/cliff.jsonl',encoding='utf8'):
        o=json.loads(l);k=o['is'];t=o['t']
        if k=='party' and o['members']: mem={m['member']:m['agent'] for m in o['members']}
        if k=='effect' and o.get('name')=='Icy Ground' and o['on']: got[o['member']].append(t)
        if k=='places':
            back={a:m for m,a in mem.items()}
            for a in o['all']:
                m=back.get(a['a'])
                if m is None or 'x' not in a: continue
                x,y=a['x'],a['y'];q=still.get(m)
                if q and (q[0],q[1])==(x,y): q[3]=t
                else:
                    if q and q[3]-q[2]>=2500: out.append((m,*q))
                    still[m]=[x,y,t,t,a.get('p',0)]
    res=[]
    for m,x,y,a,b,p in out:
        k=sum(a+200<=g<=b+600 for g in got[m]); res.append((x,y,p,b-a,k,h(x,y)))
    pickle.dump(res,open('icyyes.pkl','wb'))
    yes=[r for r in res if r[4]];no=[r for r in res if not r[4]]
    print(len(yes),len(no))
    for lab,rs in (('yes',yes),('no',no)):
        b=collections.Counter(round(r[5]/50)*50 for r in rs);print(lab,sorted(b.items()))
    low=[r for r in no if -520<r[5]<-485];print('no at the height of the lakes',len(low),[(r[0],r[1],r[3],round(r[5])) for r in low][:20])
