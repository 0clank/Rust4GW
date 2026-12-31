import sqlite3,zlib,struct,json,sys,collections
W=sys.argv[1]
c=sqlite3.connect('file:world/ground.db?mode=ro',uri=True)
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
pts=json.load(open(W+'/icy.json'))
print(len(rows),cols,(w,s,e,n),pts[0])
cl=collections.defaultdict(list)
for p in pts:
    x,y=p[2],p[3]
    cl[(round(x/3000)*3000,round(y/3000)*3000)].append(h(x,y))
for k,v in sorted(cl.items(),key=lambda a:-len(a[1])):
    v.sort(); print(k,len(v),'min',round(v[0]),'p10',round(v[len(v)//10]),'median',round(v[len(v)//2]),'p90',round(v[len(v)*9//10]),'max',round(v[-1]))
