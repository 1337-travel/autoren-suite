import json,csv,re,os
R='/root/shop/'; T=[];V=[]
def rnd(x):
    if isinstance(x,float): return round(x,2 if abs(x)<10 else 1)
    if isinstance(x,list): return [rnd(y) for y in x]
    if isinstance(x,dict): return {k:rnd(v) for k,v in x.items()}
    return x
NAMEN={'DEU020':'Hahn-Hahn, Ida','DEU027':'Ebner-Eschenbach, Marie von','DEU058':'Ebner-Eschenbach, Marie von','DEU032':'Meyer, Conrad Ferdinand','DEU077':'Reventlow, Franziska zu'}
JAHR={'Soll und Haben':1855,'Der Schüdderump':1869,'Fragment eines Romans':1847}
def autor(a): return re.sub(r'\s*[(\[][^)\]]*[)\]]','',a).strip()
def vorn(a):
    if a.count(',')!=1: return a
    n,v=[x.strip() for x in a.split(',')]; m=re.search(r'\s(von|zu|von der|de|van)$',v); return f'{v} {n}'
def worte(d): return sum(k[1] for k in d['kapitel'] if not k[2])
def prof(d):
    p=rnd(d['profil'])
    for k in ('rede','satz','stimmung','tempo'): p[k]=[round(x,1) for x in p[k]]
    p['kapitel']=[round(x) for x in p['kapitel']]
    return p
for l,L in (('deu','de'),('eng','en')):
    M={r['filename'].replace('.xml',''):r for r in csv.DictReader(open(f'{R}tsv/ELTeC-{l}_metadata.tsv'),delimiter='\t')}
    for z in open(f'{R}{l}.jsonl'):
        d=json.loads(z); f=d['datei'][:-4]; m=M.get(f) or next((r for k,r in M.items() if k.split('_')[0]==f.split('_')[0]),{})
        j=re.search(r'\d{4}',(m.get('first-edition') or '')+' '+(m.get('reference-year') or '')); tot=re.search(r'\d{4}',m.get('author-death') or '')
        t=re.sub(r'\s*[:.]?\s*(ELTeC|Ausgabe).*$','',m.get('title') or d['titel']).strip(); t=re.sub(r'\d? ?\[(.*?)\]$',r' (\1)',t); a=vorn(NAMEN.get(f) or autor((m.get('author-name') or '').strip() or d['autor']))
        if t in JAHR: j=[str(JAHR[t])]
        T.append({'id':'eltec:'+f,'t':t,'a':a,'tot':int(tot[0]) if tot else -1,'j':int(j[0]) if j else None,'l':L,'g':['roman'],'w':worte(d)})
        V.append({'id':'eltec:'+f,'titel':t,'autor':a,'jahr':int(j[0]) if j else None,'sprache':L,'genre':'roman','profil':prof(d)})
BEK=re.compile('^(lessing|goethe|schiller|kleist|buechner|hauptmann|schnitzler|nestroy|grillparzer|hebbel|wedekind|raimund|gutzkow|hofmannsthal|anzengruber|ludwig|lenz|kotzebue|iffland|grabbe|holz)-'); n={}
for z in open(R+'ger.jsonl'):
    d=json.loads(z); f=d['datei'][:-4]; s=open(f'{R}elt/ger/{f}.xml').read()
    js=[int(x) for x in re.findall(r'<event type="(?:print|premiere|written)"[^>]*?(?:when|notAfter)="(\d{4})',s)]; j=min(js) if js else None; w=worte(d)
    T.append({'id':'dracor:'+f,'t':d['titel'],'a':d['autor'],'tot':-1,'j':j,'l':'de','g':['drama'],'w':w})
    k=f.split('-')[0]
    if BEK.match(f) and w>12000 and n.get(k,0)<5: n[k]=n.get(k,0)+1; V.append({'id':'dracor:'+f,'titel':d['titel'],'autor':d['autor'],'jahr':j,'sprache':'de','genre':'drama','profil':prof(d)})
for x in T: 
    if x['j'] is None: del x['j']
D='/root/suite/crates/service/daten/'
for n_,x in (('sammlung',T),('vorbilder',V)):
    open(D+n_+'.json','w').write('[\n'+',\n'.join(json.dumps(y,ensure_ascii=False,separators=(',',':')) for y in x)+'\n]\n'); print(n_,len(x),os.path.getsize(D+n_+'.json'))
print([x for x in T if not x['t'] or not x['a']][:5]); print(sum(1 for x in T if 'j' not in x), sorted({x['tot'] for x in T})[-6:], max(x.get('j',0) for x in T))
import random; random.seed(2)
for x in random.sample(T,9): print(x)
