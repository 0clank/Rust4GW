import json,sys
# writes a bot variant in the format of the bots of the repository
src,dst=sys.argv[1:3]
b=json.load(open(src,encoding='utf8'))
def one(x):
    if isinstance(x,dict): return '{'+', '.join(json.dumps(k,ensure_ascii=False)+': '+one(v) for k,v in x.items())+'}'
    if isinstance(x,list): return '['+', '.join(one(v) for v in x)+']'
    if isinstance(x,float) and x==int(x): x=int(x)
    return json.dumps(x,ensure_ascii=False)
def many(x,d):
    t='\t'*d
    return '{\n'+',\n'.join(t+'\t'+json.dumps(k,ensure_ascii=False)+': '+(goals(v,d+1) if k=='goals' else one(v)) for k,v in x.items())+'\n'+t+'}'
def goals(v,d):
    return '[\n'+',\n'.join('\t'*(d+1)+many(g,d+1) for g in v)+'\n'+'\t'*d+']'
out='{\n'
rows=[]
for k,v in b.items():
    if k=='actions':
        acts=[]
        for a in v:
            s=one(a)
            acts.append('\t\t'+(s if len(s)<=150 and 'goals' not in a else many(a,2)))
        rows.append('\t"actions": [\n'+',\n'.join(acts)+'\n\t]')
    else: rows.append('\t'+json.dumps(k)+': '+one(v))
out+=',\n'.join(rows)+'\n}\n'
assert json.loads(out)==b
open(dst,'w',encoding='utf8',newline='').write(out)
