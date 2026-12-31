# names every downloaded recording again, by the time in its first line
import gzip,glob,json,os,sys,datetime
src,out,plain=sys.argv[1:4]
tz=datetime.timezone(datetime.timedelta(hours=1))
n=0
for f in sorted(glob.glob(src+'/*.bin')+glob.glob(src+'/*.jsonl')+glob.glob(src+'/*.txt')):
    b=open(f,'rb').read(2)
    try: data=gzip.open(f,'rb').read() if b==b'\x1f\x8b' else open(f,'rb').read()
    except Exception as e: print('bad',f,e); continue
    if not data.startswith(b'{"t":'): continue
    o=json.loads(data.split(b'\n',1)[0])
    if o.get('is')!='start': continue
    d=datetime.datetime.fromtimestamp(o['clock']/1000,tz)
    name=d.strftime('%Y-%m-%d_%H-%M-%S.')+f"{o['clock']%1000:03d}_"+(o.get('bot') or 'by hand')+'.jsonl'
    p=os.path.join(out,name)
    if not os.path.exists(p): open(p,'wb').write(data); n+=1
print(n,'new;',len(os.listdir(out)),'in all')
