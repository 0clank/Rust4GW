"""runall.py HOME OUT [--runs 6] [--seed 20] [--only a,b] [--threads 3]: HOME has mcp.exe, world, skills and bots."""
import argparse,concurrent.futures as cf,glob,os,pickle,statistics as st,subprocess,sys,time,zlib
W='C:/Users/PC/AppData/Local/Temp/claude/s/646984008753/scratchpad/w';sys.path[:0]=[W];import compare
RECS=W+'/../recs/'
M={'Wajjun':(239,'2026-12-25_10-16-03'),'Xaquang':(31,'2026-12-25_11-29-23'),'Nahpui':(265,'2026-12-25_12-04-32'),'Shenzun':(197,'2026-12-25_13-07-30'),
'Sunjiang':(256,'2026-12-25_14-02-18'),'Pongmei':(211,'2026-12-25_14-56-46'),'Archipelagos':(198,'2026-12-25_16-12-49'),'Maishang':(199,'2026-12-25_17-20-50'),
'Boreas':(247,'2026-12-25_20-19-03'),'Rhea':(202,'2026-12-25_21-12-04'),'Drazach':(195,'2026-12-25_22-15-27'),'Surf':(203,'2026-12-25_19-02-01'),
'Bukdek':(240,'2026-12-26_09-42-17'),'Morostav':(205,'2026-12-26_13-53-24'),'Melandru':(201,'2026-12-26_18-26-18'),'Ferndale':(210,'2026-12-26_17-39-37'),
'Haiju':(237,'2026-12-24_20-26-48'),'Jaya2':(196,'2026-12-24_23-39-13'),'Zen':(213,'2026-12-24_21-18-29'),'Cho':(245,'2026-12-24_16-29-04'),'Kinya':(236,'2026-12-24_14-31-25'),
'Cliff':(499,'cliff')}
S=compare.SCORED;X=S+['party died','foes killed','fights','skills of foes','attacks of foes']
def path(n):
    f=M[n][1]
    return W+'/rec/cliff.jsonl' if f=='cliff' else glob.glob(RECS+f+'*')[0]
def rec(n):
    c=f'{W}/cache/all_{n}.pkl'
    if not os.path.exists(c): pickle.dump(compare.numbers(compare.recorded(path(n))),open(c,'wb'))
    return pickle.load(open(c,'rb'))
def job(a):
    home,out,n,seed=a;i=M[n][0];d=f'{out}/{n}';t=f'{d}/{seed}.jsonl'
    if not os.path.exists(t+'.pkl'):
        bot='auto_vanquish_and_explore' if n not in('Haiju','Jaya2','Zen','Cho','Kinya') else 'auto_vanquish'
        r=subprocess.run([home+'/mcp.exe','simulate',str(i),'--runs','1','--seed',str(seed),'--events',d,'--team',path(n),'--bot',f'bots/auto/{bot}.json'],cwd=home,capture_output=True,text=True,encoding='utf8')
        if r.returncode: raise RuntimeError(n+r.stderr[-1500:])
        open(f'{d}/{seed}.said','w',encoding='utf8').write(r.stdout)
        pickle.dump(compare.read_run(t,rec(n)['_stopped_after']),open(t+'.pkl','wb'))
        if n!='Cliff' and '--keep' not in sys.argv: os.remove(t)
    return n
def table(out,names):
    sc=[];row={}
    for n in names:
        sims=[pickle.load(open(p,'rb')) for p in sorted(glob.glob(f'{out}/{n}/*.pkl'))]
        if not sims: continue
        a=rec(n);b={x:compare.mean(sims,x) for x in X};s=compare.score(a,b);sc.append(s)
        row[n]=s;print(f'{n:13}{s:7.1%}  '+''.join(f'{x[:15]}: {a[x]:6.0f} {b[x]:6.0f} | ' for x in X))
    print(f'{"All":13}{st.mean(sc):7.1%}');return row
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('home');p.add_argument('out');p.add_argument('--runs',type=int,default=6);p.add_argument('--seed',type=int,default=20);p.add_argument('--only',default='');p.add_argument('--threads',type=int,default=3);p.add_argument('--keep',action='store_true');a=p.parse_args()
    out=os.path.abspath(a.out);home=os.path.abspath(a.home);names=[n for n in M if not a.only or n.lower() in a.only.lower().split(',')]
    for n in names: os.makedirs(f'{out}/{n}',exist_ok=True)
    t0=time.time()
    with cf.ThreadPoolExecutor(a.threads) as e: list(e.map(job,[(home,out,n,a.seed+k) for n in names for k in range(a.runs)]))
    table(out,names);print(f'{time.time()-t0:.0f} s')
