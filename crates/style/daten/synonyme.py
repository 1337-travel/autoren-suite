"""Synonyme packen: aus th_de_DE_v2.dat (OpenThesaurus) und th_en_US_v2.dat (WordNet) der LibreOffice-Sammlung wird je Sprache eine Zeile pro Bedeutung.
`python3 synonyme.py <Ordner mit den beiden Dateien>`"""
import re,sys,os
def lies(p):
    l=open(p,encoding='utf-8').read().split('\n')[1:]; i=0
    while i<len(l):
        if '|' not in l[i]: i+=1; continue
        w,n=l[i].rsplit('|',1); n=int(n)
        for x in l[i+1:i+1+n]: yield w,x.split('|')
        i+=1+n
D=sys.argv[1]+'/'; Z=os.path.dirname(os.path.abspath(__file__))+'/'
G={}
for w,x in lies(D+'th_de_DE_v2.dat'):
    m=[y.strip() for y in x[1:] if y.strip() and not re.search(r'\((Oberbegriff|Unterbegriff|Antonym|Assoziation)\)',y)]
    k=frozenset(m)
    if len(k)>1: G.setdefault(k,m)
s='\n'.join(sorted(';'.join(g) for g in G.values())); open(Z+'de.synonyme','w',encoding='utf-8').write(s)
E={}
for w,x in lies(D+'th_en_US_v2.dat'):
    m=[w]+[y.strip() for y in x[1:] if not re.search(r'\((generic|related) term\)',y) and '(antonym)' not in y]
    sim=[y.replace(' (similar term)','') for y in m]
    m=list(dict.fromkeys(sim)); k=(x[0],frozenset(m))
    if len(m)>1: E.setdefault(k,m)
s='\n'.join(sorted(';'.join(g) for g in E.values())); open(Z+'en.synonyme','w',encoding='utf-8').write(s)
