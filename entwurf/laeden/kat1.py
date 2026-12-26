import re,os,json,glob,collections,subprocess
R='gf/'
def pb(t):
    """Kleiner Leser für das Textformat, Zeile für Zeile."""
    st=[collections.defaultdict(list)]
    for z in t.splitlines():
        z=z.strip()
        if not z or z[0]=='#': continue
        if z.endswith('{'): n=collections.defaultdict(list); st[-1][z[:-1].strip(' :')].append(n); st.append(n)
        elif z=='}': st.pop()
        else:
            k,_,v=z.partition(':'); v=v.strip()
            st[-1][k].append(re.sub(r'\\(.)',r'\1',v[1:-1]) if v[:1] in '"\'' and len(v)>1 else v)
    return st[0]
K=[]
for p in sorted(glob.glob(R+'ofl/*/METADATA.pb')+glob.glob(R+'apache/*/METADATA.pb')+glob.glob(R+'ufl/*/METADATA.pb')):
    m=pb(re.sub(r'(?m)^\s*#.*$','',open(p,encoding='utf8').read())); s=set(m['subsets'])
    if 'latin' not in s: continue
    prim=(m['primary_script'] or [''])[0]
    if prim and prim not in('Latn',''): continue
    d=os.path.dirname(p)[len(R):]
    ax={a['tag'][0]:(float(a['min_value'][0]),float(a['max_value'][0])) for a in m['axes']}
    f=[(x['filename'][0],x['style'][0]=='italic',int(x['weight'][0])) for x in m['fonts']]
    K.append(dict(dir=d,name=m['name'][0],des=(m['designer'] or [''])[0],lic=m['license'][0],kat=(m['category'] or [''])[0],datum=(m['date_added'] or [''])[0],files=f,axes=ax,copy=m['fonts'][0]['copyright'][0] if m['fonts'][0]['copyright'] else '',ext='latin-ext' in s,cjk=any(x.startswith(('chinese','japanese','korean')) for x in s)))
K=[k for k in K if not k['cjk']]
print(len(K),collections.Counter(k['lic'] for k in K),collections.Counter(k['kat'] for k in K))
paths=set()
for k in K:
    v='wght' in k['axes']
    up=[f for f in k['files'] if not f[1]] or k['files']; r=min(up,key=lambda f:abs(f[2]-400)); k['reg']=r[0]; paths.add(k['dir']+'/'+r[0])
    # Größe aller Dateien brauchen wir auch, sie stehen im Baum
json.dump(K,open('k1.json','w')); open('paths','w').write('\n'.join(sorted(paths)))
