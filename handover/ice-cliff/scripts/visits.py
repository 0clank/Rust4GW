import glob,json,sqlite3,sys
def h(s):
    x=0xcbf29ce484222325
    for b in s.encode(): x=((x^b)*0x100000001b3)&0xffffffffffffffff
    return f'{x:016x}'
c=sqlite3.connect('file:repo/world/world.db?mode=ro',uri=True)
known={}
for t in ('visit','npc_visit','party_visit','animal_visit'):
    cols=[r[1] for r in c.execute(f'pragma table_info({t})')]
    for r in c.execute(f'select * from {t}'):
        d=dict(zip(cols,r)); known.setdefault(d.get('recording') or d.get('visit'),{})[t]=d.get('map')
have={}
for f in sorted(glob.glob('recs/*.jsonl')):
    clock=None
    for l in open(f,encoding='utf8'):
        if clock is None: clock=json.loads(l)['clock']
        if '"is":"map"' in l or '"is":"arriv' in l:
            o=json.loads(l); have[h(f"{clock} {o['t']}")]=(f,o.get('id') or o.get('map'),o['t'])
miss={k:v for k,v in known.items() if k not in have}
print(len(known),'known',len(miss),'missing');
for k,v in miss.items(): print(k,v)
files={}
for k,(f,m,t) in have.items(): files.setdefault(f,[]).append(k in known)
print('never in the database:');[print(' ',f,len(v)) for f,v in files.items() if not any(v)]
if len(sys.argv)>1:
    import shutil,os
    os.makedirs(sys.argv[1],exist_ok=True)
    for f in glob.glob(sys.argv[1]+'/*.jsonl'): os.remove(f)
    for f,v in files.items():
        if any(v): shutil.copy(f,sys.argv[1])
    print(len(os.listdir(sys.argv[1])),'copied')
