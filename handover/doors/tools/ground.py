import sqlite3,zlib,struct,sys,math
g=sqlite3.connect('file:C:/Users/PC/Projects/Rust4GW/world/ground.db?mode=ro',uri=True)
def load(f):
    west,south,east,north,b=g.execute("select west,south,east,north,ground from landscape where file=?",(f,)).fetchone()
    d=zlib.decompress(b); n=len(d)//4; v=struct.unpack('<%di'%n,d)
    np,nl,ne=v[:3]; p=3; cols=[]
    def take(c):
        global_p=take.p; out=[];s=0
        for x in v[global_p:global_p+c]: s+=x; out.append(s)
        take.p+=c; return out
    take.p=3
    cols=[take(np) for _ in range(7)]
    links=(take(nl),take(nl)); ex=(take(ne),take(ne))
    return (west,south,east,north),list(zip(*cols)),list(zip(*links)),list(zip(*ex))
if __name__=='__main__':
    for f in (216057,216012,210292):
        b,p,l,e=load(f); print(f,b,len(p),'pieces',len(l),'links; planes',sorted({x[0] for x in p})[:20],'exits',e)
