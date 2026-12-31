import re,sys,collections
t=open(sys.argv[1],encoding='utf8',errors='replace').read()
C=collections.Counter();T=collections.defaultdict(list)
for m in re.finditer(r'Lost after (\d+):(\d+) min, because (.*?) died(.*)',t):
    s=int(m[1])*60+int(m[2]); st=m[4]
    talon='Talon Silverwing closes' in st
    first='foes come out of the first portals' in st
    k='before the gates' if not talon and not first else 'Talon was dead, portals open' if first else 'after Talon closed them'
    C[k]+=1;T[k].append((s,m[3].split()[-1]))
print(C)
for k in T: print('  ',k,sorted(T[k]))
W=re.findall(r'Won after.*',t); print('won with Talon',sum('Talon Silverwing closes' in w for w in W),'without',sum('foes come out of the first portals' in w for w in W))
