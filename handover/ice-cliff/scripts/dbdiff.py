import sqlite3,sys,collections
a,b=[sqlite3.connect(f'file:{p}?mode=ro',uri=True) for p in sys.argv[1:3]]
tabs=lambda c:{r[0] for r in c.execute("select name from sqlite_master where type='table'")}
A,B=tabs(a),tabs(b);print('only in one:',A^B)
show=int(sys.argv[3]) if len(sys.argv)>3 else 3
for t in sorted(A&B):
    ra,rb=[collections.Counter(c.execute(f'select * from "{t}"')) for c in (a,b)]
    x,y=ra-rb,rb-ra
    if x or y:
        print(t,'gone',sum(x.values()),'new',sum(y.values()),'of',sum(ra.values()))
        for n,s in (('-',x),('+',y)):
            for r in list(s)[:show]: print('   ',n,str(r)[:200])
