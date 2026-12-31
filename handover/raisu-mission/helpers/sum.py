import re,sys,collections
t=open(sys.argv[1],encoding='utf8',errors='replace').read()
W=re.findall(r'Won after (\d+):(\d+) min',t); L=re.findall(r'Lost after (\d+):(\d+) min, because (.*?) died',t); O=len(re.findall(r'^\s*Run \d+',t,re.M))
w=sorted(int(a)*60+int(b) for a,b in W)
print('won',len(W),'lost',len(L),'median',f'{w[len(w)//2]//60}:{w[len(w)//2]%60:02}' if w else '-')
print('  lost at',sorted((int(a)*60+int(b),c.split()[-1]) for a,b,c in L))
