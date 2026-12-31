import sqlite3,collections
c=sqlite3.connect('file:../new/world/world.db?mode=ro',uri=True)
o=sqlite3.connect('file:../againold/world/world.db?mode=ro',uri=True)
nm=dict(c.execute('select model,name from seen_foe'))
def vals(db,what):
    d=collections.defaultdict(collections.Counter)
    for m,h,l,v,n in db.execute("select s.seen_foe,s.hard,s.level,v.value,v.count from seen_value v join seen_stats s on s.id=v.stats where v.measure=?",(what,)): d[m,l][v]+=n
    return d
a,b=vals(o,'damage'),vals(c,'damage');aa,ba=vals(o,'attacks'),vals(c,'attacks')
if __name__=='__main__':
    print(c.execute("select sql from sqlite_master where name='foe_weapon'").fetchone()[0])
    f=lambda d:' '.join(f'{k}x{n}' for k,n in sorted(d.items(),key=lambda x:int(x[0]))[:14])
    for r in c.execute("select * from foe_weapon"):
        m,l=r[0],r[1]
        print(nm.get(m),r[1:],'| old',sum(a[m,l].values()),'new',sum(b[m,l].values()),'| crit old',aa[m,l]['critical'],'/',aa[m,l]['hit'],'new',ba[m,l]['critical'],'/',ba[m,l]['hit'],'|',f(b[m,l]))
