import json,csv,pickle,collections,re,struct,sys
K={k['dir']:k for k in json.load(open('k1.json'))}; R,P=pickle.load(open('k2.pkl','rb'))
T=collections.defaultdict(dict)
for z in csv.reader(open('gf/tags/all/families.csv',encoding='utf8')):
    if len(z)>=4 and z[2].startswith('/'):
        try: T[z[0]][z[2]]=max(T[z[0]].get(z[2],0),float(z[3]))
        except ValueError: pass
names={k['name'] for k in K.values()}
def weg(k):
    n=k['name']
    if set(R[k['dir']]['de'])&set('äöüÄÖÜß'): return 1
    if n.endswith(' SC') and n[:-3] in names: return 1
    if re.search(r'Guides|Guideline|GDL|Barcode|Redacted|Flow (Block|Circular|Rounded)|Ink$|Noto |Bitcount|jsMath|Sixtyfour|Tint$|Spice$|Color|Libertinus Keyboard',n): return 1
    if n.startswith('Playwrite') and not re.match(r'Playwrite (DE|AT)\b',n): return 1
    return 0
G={d:k for d,k in K.items() if not weg(k)}
# Von Hand geprüfte Liste guter Leseschriften, die beste Reihenfolge für Romane zuerst
TEXT='EB Garamond;Literata;Crimson Pro;Crimson Text;Libre Caslon Text;Cormorant Garamond;Source Serif 4;Newsreader;Lora;Libre Baskerville;Vollkorn;Alegreya;Spectral;PT Serif;Gelasio;Gentium Book Plus;Gentium Plus;Cardo;Sorts Mill Goudy;Linden Hill;IM Fell DW Pica;Goudy Bookletter 1911;Neuton;Merriweather;Bitter;Faustina;Petrona;STIX Two Text;Libertinus Serif;Rosarivo;Ibarra Real Nova;Castoro;Baskervville;Fanwood Text;Bona Nova;Brygada 1918;Playfair;Fraunces;Average;Alike;Quattrocento;Gilda Display;Noticia Text;Tinos;Charis SIL;Kreon;Besley;Zilla Slab;Domine;Instrument Serif;Young Serif;Piazzolla;Manuale;Ovo;Caudex;Radley;Old Standard TT;Playpen Sans'.split(';')
LESE='Atkinson Hyperlegible;Atkinson Hyperlegible Next;Lexend;Andika;Lexend Deca;Comic Neue;Inclusive Sans;Reddit Sans'.split(';')
def b(n,*t): return max([T[n].get(x,0) for x in t]+[0])
ZW={}
E=[]
for d,k in G.items():
    n=k['name']; r=R[d]; kat=k['kat']; q=min(T[n].get('/Quality/Drawing',50),T[n].get('/Quality/Spacing',50))
    kurs=any(f[1] for f in k['files']); fett='wght' in k['axes'] and k['axes']['wght'][1]>=650 or any(f[2]>=600 and not f[1] for f in k['files'])
    z={}
    if n in TEXT: z['text']=1000-TEXT.index(n)*8
    elif kat=='SERIF' and kurs and fett and q>=60 and r['xh']<.56: z['text']=300+q
    if kat=='SANS_SERIF' and kurs and fett and q>=70: z['sans']=q+(60 if b(n,'/Sans/Humanist')>50 else 0)+(100 if n in('Source Sans 3','Alegreya Sans','PT Sans','Lato','Open Sans','Fira Sans','Cabin','Gillius ADF','Mulish','Nunito Sans','IBM Plex Sans','Work Sans','Figtree') else 0)
    if n in LESE: z['leicht']=1000-LESE.index(n)*10
    if kat=='MONOSPACE' or b(n,'/Monospace/Monospace')>50 or n in('Special Elite','Cutive','Cutive Mono','Courier Prime','Kite One'): z['maschine']=q+(400 if n in('Courier Prime','Special Elite','Cutive Mono','Anonymous Pro','IBM Plex Mono','Cousine','Nanum Gothic Coding','Syne Mono','Xanh Mono','Kode Mono') else 0)
    if kat=='HANDWRITING' or b(n,'/Script/Handwritten','/Script/Informal','/Script/Formal')>50: z['hand']=q+b(n,'/Script/Handwritten')/2
    if kat=='DISPLAY' or 'text' not in z and kat in('SERIF','SANS_SERIF') or b(n,'/Serif/Didone','/Slab/Clarendon','/Serif/Fat Face')>40: z['titel']=q+b(n,'/Expressive/Sophisticated','/Expressive/Vintage')/4
    if b(n,'/Purpose/Learn To Write')>30 or n.startswith('Playwrite') or n in('Andika','Lexend'): z['schule']=q+(100 if ' DE ' in n else 0)
    g={'krimi':(b(n,'/Theme/Distressed')*.8+b(n,'/Expressive/Rugged')*.5+b(n,'/Expressive/Competent')*.3 if b(n,'/Expressive/Cute','/Expressive/Childlike','/Expressive/Playful')<30 and kat!='HANDWRITING' else 0),
       'fantasy':max(b(n,'/Theme/Medieval'),b(n,'/Theme/Blackletter')*.8,b(n,'/Theme/Tuscan')*.5,b(n,'/Serif/Old Style Garalde','/Serif/Humanist Venetian')*.45),
       'liebe':max(b(n,'/Script/Formal')*.9,b(n,"/Seasonal/Valentine's Day")*.8,b(n,'/Serif/Didone')*.7) if b(n,'/Theme/Wacky')<30 else 0,
       'scifi':max(b(n,'/Expressive/Futuristic'),b(n,'/Theme/Techno'),b(n,'/Theme/Pixel')*.6),
       'historisch':max(b(n,'/Expressive/Vintage')*.7,b(n,'/Theme/Woodtype'),b(n,'/Theme/Art Nouveau'),b(n,'/Theme/Art Deco'),b(n,'/Serif/Old Style Garalde','/Serif/Humanist Venetian')*.7),
       'humor':max(b(n,'/Expressive/Playful')*.7,b(n,'/Theme/Wacky'),b(n,'/Expressive/Happy')*.8),
       'grusel':max(b(n,'/Seasonal/Halloween'),b(n,'/Theme/Distressed')*.6,b(n,'/Theme/Blackletter')*.6),
       'kinder':max(b(n,'/Expressive/Childlike'),b(n,'/Expressive/Cute')*.9,b(n,'/Sans/Rounded')*.5),
       'sach':max(b(n,'/Expressive/Business')*.7,b(n,'/Sans/Grotesque','/Sans/Neo Grotesque')*.8,b(n,'/Expressive/Competent')*.6) if kat in('SANS_SERIF','SERIF') and kurs else 0}
    g={x:round(min(v,100)*(.4+q/170)) for x,v in g.items() if v>=30}
    fl=[] if set(r['de'])-set('‹›€‚‘') else ['d']
    if kurs: fl.append('k')
    if fett: fl.append('f')
    if 'smcp' in r['feat']: fl.append('c')
    if 'onum' in r['feat'] or r.get('mz'): fl.append('m')
    if 'liga' in r['feat']: fl.append('l')
    if r['gross']: fl.append('S')
    # Dateien: Normal, Kursiv und bei festen Stärken zusätzlich Fett und Fett kursiv
    F=[]
    for it in (False,True):
        c=[f for f in k['files'] if f[1]==it]
        if not c: continue
        if 'wght' in k['axes'] or len({f[0] for f in c})==1:
            a=k['axes'].get('wght'); w=[int(a[0]),int(a[1])] if a else [c[0][2],c[0][2]]; F.append([c[0][0],int(it),*w]); continue
        nm=min(c,key=lambda f:(abs(f[2]-400),f[2])); F.append([nm[0],int(it),nm[2],nm[2]])
        ft=[f for f in c if 600<=f[2]<=800 and f is not nm]
        if ft: ft=min(ft,key=lambda f:abs(f[2]-700)); F.append([ft[0],int(it),ft[2],ft[2]])
    E.append(dict(id=d,n=n,d=k['des'].replace(', ',', ')[:90],l=k['lic'],k=kat[:2],f=''.join(fl),z={a:round(v) for a,v in z.items()},g=g,x=r['xh'],b=r['n'],kb=round(r['size']/1024),F=F,j=k['datum'][:4],rfn='Reserved' in k['copy']))
KUR={'krimi':'Oswald;Bebas Neue;Anton;League Gothic;Special Elite;Barlow Condensed;Archivo Narrow;Big Shoulders;Staatliches;Fjalla One;Antonio;Pathway Gothic One;Saira Condensed;Teko','fantasy':'Cinzel;Cinzel Decorative;Almendra;IM Fell English;Metamorphous;MedievalSharp;Uncial Antiqua;UnifrakturMaguntia;Pirata One;Marcellus;Grenze Gotisch;Macondo;Cormorant Unicase;Caesar Dressing','liebe':'Playfair Display;Great Vibes;Dancing Script;Parisienne;Pinyon Script;Cormorant;Bodoni Moda;Italiana;Alex Brush;Allura;Sacramento;Tangerine;Petit Formal Script;Rouge Script','scifi':'Orbitron;Exo 2;Rajdhani;Audiowide;Michroma;Syncopate;Oxanium;Space Grotesk;Aldrich;Electrolize;Quantico;Tomorrow;Zen Dots;Chakra Petch','historisch':'IM Fell DW Pica;IM Fell English;Playfair Display;Cinzel;Cormorant Garamond;Limelight;Poiret One;Goudy Bookletter 1911;Old Standard TT;Sorts Mill Goudy;Rye;Federo;Abril Fatface;Libre Caslon Display','humor':'Bangers;Luckiest Guy;Fredoka;Baloo 2;Lobster;Chewy;Boogaloo;Bubblegum Sans;Lilita One;Titan One;Knewave;Carter One','grusel':'Creepster;Nosifer;Butcherman;Eater;Metal Mania;New Rocker;Jolly Lodger;Rubik Wet Paint;Griffy;Grenze Gotisch;Special Elite;Rock Salt','kinder':'Fredoka;Baloo 2;Andika;Playpen Sans;Comic Neue;Schoolbell;Patrick Hand;Gochi Hand;Sniglet;Grandstander;DynaPuff;Itim;Balsamiq Sans','sach':'Source Sans 3;Inter;Roboto Slab;Libre Franklin;Work Sans;IBM Plex Sans;DM Sans;Merriweather Sans;Archivo;Montserrat;Barlow;Manrope;Public Sans;Fira Sans'}
KZW={'titel':'Playfair Display;Cinzel;Cormorant;Bodoni Moda;DM Serif Display;Abril Fatface;Marcellus;Oswald;Bebas Neue;Josefin Sans;Poiret One;Raleway;Montserrat;Libre Caslon Display;Yeseva One;Prata;Forum;Rufina;Italiana;Cormorant Infant','hand':'Caveat;Kalam;Patrick Hand;Shadows Into Light;Indie Flower;Homemade Apple;Reenie Beanie;Nothing You Could Do;La Belle Aurore;Covered By Your Grace;Architects Daughter;Gloria Hallelujah;Sacramento;Dancing Script;Great Vibes'}
N={e['n']:e for e in E}
for a,q in((KUR,'g'),(KZW,'z')):
    for g,l in a.items():
        for i,n in enumerate(l.split(';')):
            if n in N: N[n][q][g]=1000-i*10
            else: print('nicht da',g,n)
E.sort(key=lambda e:e['n'].lower())
print(len(E),{z:sum(z in e['z'] for e in E) for z in('text','sans','leicht','maschine','hand','titel','schule')},{g:sum(g in e['g'] for e in E) for g in('krimi','fantasy','liebe','scifi','historisch','humor','grusel','kinder','sach')})
print('ohne Zweck',[e['n'] for e in E if not e['z']][:10]); print('fehlt',[x for x in TEXT+LESE if x not in {e['n'] for e in E}])
for z in('text','sans','maschine','hand','titel'): print(z,[e['n'] for e in sorted(E,key=lambda e:-e['z'].get(z,0))[:14]])
for z in('krimi','fantasy','liebe','scifi','historisch','humor','grusel','kinder','sach'): print(z,[e['n'] for e in sorted(E,key=lambda e:-e['g'].get(z,0))[:14]])
blob=b''; 
for e in E: e['p']=[len(blob),len(P[e['id']])]; blob+=P[e['id']]
json.dump({'stand':'ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9','datum':'2026-12-24','schriften':E},open('schriften.json','w'),ensure_ascii=False,separators=(',',':')); open('proben.bin','wb').write(blob)
import os; print(os.path.getsize('schriften.json'),len(blob))
