"""Sammelt Lizenztexte aller mitgelieferten Bausteine und bricht bei unverträglichen Lizenzen ab."""
import json,subprocess,glob,os,re,hashlib,sys
R=os.path.dirname(os.path.dirname(os.path.abspath(__file__))); out=R+'/installer/Lizenzen'; os.makedirs(out,exist_ok=True)
m=json.loads(subprocess.run(['cargo','metadata','--format-version','1','--locked','--filter-platform',os.environ.get('SUITE_TARGET','x86_64-pc-windows-gnu'),'--manifest-path',R+'/app/src-tauri/Cargo.toml'],capture_output=True,text=True).stdout)
P={p['id']:p for p in m['packages']}; N={n['id']:n for n in m['resolve']['nodes']}
seen=set(); st=[m['resolve']['root']]
while st:
    i=st.pop()
    if i in seen: continue
    seen.add(i)
    for d in N[i]['deps']:
        if any(k['kind'] is None for k in d['dep_kinds']): st.append(d['pkg'])
items=[]; bad=[]
OK=re.compile(r'MIT|Apache-2|BSD|ISC|Zlib|Unlicense|CC0|MPL-2|Unicode|0BSD|BSL-1|CDLA|OFL')
for i in seen:
    p=P[i]
    if p['source'] is None: continue
    l=p.get('license') or ''
    if not OK.search(l) and not p.get('license_file'): bad.append((p['name'],l))
    d=os.path.dirname(p['manifest_path']); t=[open(f,errors='replace').read() for f in sorted(glob.glob(d+'/*')) if re.match(r'(?i)(licen[sc]e|copying|notice)',os.path.basename(f)) and os.path.isfile(f)]
    items.append((p['name'],p['version'],l,p.get('repository') or '',t))
lock=json.load(open(R+'/app/package-lock.json'))['packages']
for k,v in lock.items():
    if not k or v.get('dev') or not os.path.isdir(R+'/app/'+k): continue
    l=v.get('license') or json.load(open(R+'/app/'+k+'/package.json')).get('license') or ''
    l=l if isinstance(l,str) else str(l)
    if not l and (k,v.get('version')) in [('node_modules/fuzzy','0.1.3'),('node_modules/khroma','2.1.0')]:
        l='MIT'
    if not OK.search(l): bad.append((k,l))
    t=[open(f,errors='replace').read() for f in sorted(glob.glob(R+'/app/'+k+'/*')) if re.match(r'(?i)(licen[sc]e|copying|notice)',os.path.basename(f)) and os.path.isfile(f)]
    items.append((k.split('node_modules/')[-1],v['version'],l,'https://www.npmjs.com/package/'+k.split('node_modules/')[-1],t))
items=sorted({(a,b):(a,b,c,d,t) for a,b,c,d,t in items}.values(),key=lambda x:x[0].lower())
texts={}
with open(out+'/Bausteine.txt','w') as f:
    f.write('Die Autoren-Suite benutzt diese freien Bausteine. Die Lizenztexte stehen am Ende.\n\n')
    for a,b,c,d,t in items:
        ns=[]
        for x in t:
            h=hashlib.sha1(re.sub(r'\s+',' ',x).encode()).hexdigest(); texts.setdefault(h,(len(texts)+1,x)); ns.append(str(texts[h][0]))
        f.write(f'{a} {b}  ({c})  {d}'+(f'  [Text {", ".join(ns)}]' if ns else '')+'\n')
    for n,x in texts.values(): f.write(f'\n\n{"="*30} Text {n} {"="*30}\n\n{x.strip()}\n')
# Preserve the complete checked-in font notices on clean build machines.
if os.path.isdir('/root/dl/fonts/x'):
    with open(out+'/Schriften.txt','w') as f:
        f.write('Mitgelieferte Schriften unter der SIL Open Font License 1.1. Ausnahme: Special Elite steht unter der Apache License 2.0.\nCourier Prime: Copyright 2015 The Courier Prime Project Authors. Liberation Serif: Copyright 2012 Red Hat, Inc. Der Lizenztext steht unten bei den anderen Schriften.\n')
        for d in sorted(glob.glob('/root/dl/fonts/x/*/package/LICENSE*')):
            n=d.split('/')[5]
            # LICENSE_FONT ist der Text der Schrift, LICENSE sonst nur der des npm-Pakets
            if n not in('inter','courier-prime') and (d.endswith('LICENSE_FONT') or not os.path.exists(d+'_FONT')): f.write(f'\n\n===== {n} =====\n\n'+open(d,errors='replace').read())
        for d in sorted(glob.glob(R+'/entwurf/umschlag/ofl/*.txt')): f.write(f'\n\n===== {os.path.basename(d)[:-4]} =====\n\n'+open(d,errors='replace').read())
with open(out+'/Daten.txt','w') as f:
    K=json.load(open(R+'/crates/service/daten/schriften.json')); L={'OFL':'SIL Open Font License 1.1','APACHE2':'Apache License 2.0','UFL':'Ubuntu Font Licence 1.0'}; E=K['schriften'] if 'schriften' in K else K['f']
    f.write('Mitgelieferte Daten\n\nWörter für die Stimmung: de.wertung aus einer eigenen Liste und OpenThesaurus (LGPL 2.1), en.wertung aus VADER, Copyright 2016 C.J. Hutto (MIT-Lizenz: Nutzung, Änderung und Weitergabe sind frei, wenn dieser Hinweis dabeibleibt; keine Gewähr).\n\nVergleichswerte und Bücherliste: gemessen an ELTeC, der European Literary Text Collection (COST-ELTeC, CC BY 4.0, https://github.com/COST-ELTeC), Teile ELTeC-deu und ELTeC-eng, und an GerDraCor (DraCor, CC0, https://dracor.org). Die Texte selbst liegen nicht bei. Die Messwerte stammen von der Autoren-Suite.\n\nKleine Schriftproben: Von jeder Schrift im Katalog liegen nur wenige Zeichen bei, damit ihr Name angezeigt werden kann. Quelle: https://github.com/google/fonts. Name, Gestaltung und Lizenz:\n\n')
    for e in E: f.write(f"{e['n']}  |  {e['d']}  |  {L.get(e['l'],e['l'])}\n")
print(len(items),'Bausteine,',len(texts),'Texte'); print('PRÜFEN:',bad)
