"""Wertende Wörter für die Stimmungskurve. Deutsch: eigene Startliste, ausgebreitet über die Bedeutungsgruppen von OpenThesaurus. Englisch: VADER (C.J. Hutto, MIT-Lizenz), nur gewöhnliche Wörter."""
import re,sys,random,collections
Z='/root/suite/crates/style/daten/'
P3='glücklich Glück Freude jubeln wunderbar herrlich lieben Liebe Triumph selig begeistert Begeisterung Paradies traumhaft überglücklich großartig fantastisch Erlösung strahlen Jubel innig Wonne beglückend hinreißend'.split()
P2='schön froh freuen lachen lächeln Hoffnung hoffen gut zärtlich Zärtlichkeit Freund Freundin Freundschaft umarmen Umarmung küssen Kuss warmherzig liebevoll sanft gelingen Erfolg erfolgreich siegen Sieg Gewinn gewinnen retten Rettung sicher Sicherheit geborgen Geborgenheit Trost trösten dankbar Dank danken stolz mutig Mut tapfer tröstlich heiter fröhlich vergnügt lustig munter Vertrauen vertrauen vertraut Friede friedlich genießen Genuss köstlich lecker liebenswert freundlich herzlich großzügig gütig Güte klug begabt Wunder bewundern Bewunderung loben Lob Fest feiern Geschenk schenken frei Freiheit Heimat gesund heilen Heilung zufrieden Zufriedenheit Ehre angenehm gemütlich hübsch anmutig bezaubernd entzückt reizend prächtig hell leuchten blühen Segen segnen treu Treue versöhnen Versöhnung begeistern erleichtert Erleichterung hilfsbereit helfen Hilfe ehrlich edel sympathisch charmant perfekt Spaß Vergnügen erfreulich bereichern leidenschaftlich zuversichtlich Zuversicht ermutigen verliebt Verliebtheit romantisch elegant wertvoll Schatz willkommen'.split()
P1='ruhig still lebendig wach leicht neu Licht Sonne warm Wärme klar interessant neugierig offen richtig wichtig stark Kraft kräftig bereit weich spielen singen tanzen Lied Musik gemeinsam behutsam lebhaft Ruhe Frühling Blume duften nett höflich geduldig gelassen schützen Schutz nützlich fähig gerecht aufmerksam'.split()
N3='Tod tot töten sterben Mord ermorden Mörder morden Qual quälen Folter foltern Hölle Hass hassen entsetzlich grauenhaft Grauen Verzweiflung verzweifelt Leiche Massaker Gemetzel vernichten Vernichtung grausam Grausamkeit Katastrophe Todesangst abscheulich Schrecken schrecklich furchtbar Entsetzen hinrichten Selbstmord vergewaltigen'.split()
N2='traurig Trauer weinen Träne schluchzen Schmerz schmerzen schmerzhaft Leid leiden Angst ängstlich fürchten Furcht Panik schreien Wut wütend zornig Zorn Streit streiten schlagen Schlag verletzen Verletzung verwundet Wunde Blut bluten krank Krankheit Fieber elend Elend Not Armut hungern Verrat verraten Verräter lügen Lüge Lügner betrügen Betrug stehlen Dieb Verbrechen Verbrecher Schuld schuldig Scham schämen Schande Verlust verlieren scheitern Niederlage einsam Einsamkeit verlassen verloren hoffnungslos bitter Bitterkeit Ekel ekelhaft widerlich hässlich böse Bosheit gemein gefährlich Gefahr drohen Drohung bedrohlich bedrohen Krieg Kampf kämpfen Feind feindlich angreifen Angriff zerstören Zerstörung brechen zerbrechen fluchen Fluch verfluchen verachten Verachtung demütigen Demütigung beleidigen Beleidigung enttäuscht Enttäuschung enttäuschen bereuen Reue Kummer Sorge sorgenvoll verzweifeln schlimm schlecht übel Unglück unglücklich unheimlich düster finster gruselig Gespenst Gift vergiften ertrinken ersticken gefangen Gefängnis fesseln Strafe bestrafen Rache rächen eifersüchtig Eifersucht Neid neidisch gierig Gier brutal Gewalt gewalttätig rücksichtslos kaltblütig peinlich erschrecken erschrocken zittern hilflos Hilflosigkeit wehrlos jämmerlich erbärmlich Unfall Waffe Messer schießen Schuss Feuer brennen Sturm Grab begraben Friedhof Sarg Witwe verwaist verhasst trostlos'.split()
N1='müde Müdigkeit kalt Kälte frieren dunkel Dunkelheit leer Leere schwer schwach Schwäche grau alt nervös unruhig Unruhe ungeduldig stumm langweilig Langeweile fremd schmutzig Schmutz nass verwirrt Verwirrung zweifeln Zweifel falsch Fehler misstrauisch Misstrauen seltsam streng scharf hart stur spöttisch höhnisch schweigen stöhnen seufzen zögern erschöpft Erschöpfung Schatten verstecken fliehen Flucht warnen Warnung klagen Klage Problem schwierig Schwierigkeit stören ärgerlich Ärger ärgern lästig dumm albern feige unsicher'.split()
S={}
for l,v in((P3,3),(P2,2),(P1,1),(N3,-3),(N2,-2),(N1,-1)):
    for w in l: S[w]=v
G=[[re.sub(r'\s*\([^)]*\)','',x).strip() for x in z.split(';')] for z in open(Z+'de.synonyme',encoding='utf8').read().split('\n')]
G=[[w for w in g if w and ' ' not in w and w.replace('-','').isalpha()] for g in G]; G=[g for g in G if len(g)>1]
W=collections.defaultdict(list)
for i,g in enumerate(G):
    for w in g: W[w].append(i)
def breite(S,runden=3):
    v={w:float(x) for w,x in S.items()}
    for r in range(runden):
        gw={}
        for i,g in enumerate(G):
            x=[v[w] for w in g if w in v]
            if x and len(x)/len(g)>=(.12 if r==0 else .25): gw[i]=(sum(x)/len(x),len(x)/len(g))
        n=dict(v)
        for w,l in W.items():
            if w in S: continue
            x=[gw[i] for i in l if i in gw]
            if not x: continue
            d=len(x)/len(l)           # Anteil der Bedeutungen, die überhaupt werten: Mehrdeutiges bleibt neutral
            m=sum(a*min(1,b*3) for a,b in x)/len(x)*d*.8
            if len({(a>0) for a,_ in x})>1 and abs(m)<1: continue
            if abs(m)>=.45: n[w]=m
        v=n
    return v
# Probe: ein Fünftel der Startliste zurückhalten, wird das Vorzeichen richtig erraten?
random.seed(4); K=list(S); random.shuffle(K); ok=ges=ge=0
for t in range(5):
    H=set(K[t::5]); v=breite({w:x for w,x in S.items() if w not in H})
    for w in H:
        ges+=1
        if w in v: ge+=1; ok+=(v[w]>0)==(S[w]>0)
print('zurückgehalten',ges,'gefunden',ge,'Vorzeichen richtig %.1f %%'%(100*ok/ge))
v=breite(S); print(len(v),sum(x>0 for x in v.values()),sum(x<0 for x in v.values()))
random.seed(1); print([(w,round(v[w],1)) for w in random.sample(sorted(v),60)])
open(Z+'de.wertung','w',encoding='utf8').write('\n'.join(f'{w}\t{x:.1f}' for w,x in sorted(v.items())))
E=[]
for z in open(__import__('glob').glob('/root/shop/vdx/**/vader_lexicon.txt',recursive=True)[0],encoding='utf8'):
    a=z.split('\t')
    if re.fullmatch(r"[a-z]{3,}",a[0]) and a[0] not in('lol','lmao','omg','wtf','haha','hahaha'): E.append(f'{a[0]}\t{float(a[1]):.1f}')
open(Z+'en.wertung','w').write('\n'.join(E)); print('en',len(E))
