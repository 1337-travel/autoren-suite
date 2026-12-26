#!/usr/bin/env python3
"""Build the practice book from Goethe's public-domain Wilhelm Meisters Lehrjahre (about 200,000 words). Run sample_book.py <directory with UTF-8 files 1.u through 8.u> <output.zip>."""
import re, sys, json, zipfile
Z = 'Erstes Zweites Drittes Viertes Fünftes Sechstes Siebentes Siebtes Achtes Neuntes Zehntes Eilftes Elftes Zwölftes Dreizehntes Vierzehntes Fünfzehntes Sechzehntes Siebzehntes Achtzehntes Neunzehntes Zwanzigstes'.split()
KAP = re.compile(r'^\s*(' + '|'.join(Z) + r')\s+Kapitel\s*$', re.M)
def typo(t):
    t = re.sub(r'\s+', ' ', t).strip()
    # Converting characters into German quotes
    out, on = [], False
    for i, c in enumerate(t):
        if c == '"':
            on = not on if i else True
            out.append('„' if on else '“')
        else: out.append(c)
    t = ''.join(out)
    t = re.sub(r"(?<=\w)'(?=\w)|(?<=\w)'", '’', t)
    t = re.sub(r"'", '’', t)
    return t.replace(' -- ', ' – ').replace(' - ', ' – ').replace('--', ' – ').replace('...', '…')
def absaetze(t):
    v = []
    for p in re.split(r'\n\s*\n', t):
        l = [x.rstrip() for x in p.split('\n') if x.strip()]
        if not l or re.match(r'^\s*[IVX]+\. Buch, \d+\. Kapitel', l[0]) or 'Gutenberg' in p: continue
        if len(l) >= 3 and max(len(x.strip()) for x in l) < 52: v.append({'v': [typo(x) for x in l]})
        else: v.append(typo(' '.join(l)))
    return v
buch = []
for i in range(1, 9):
    t = open(f'{sys.argv[1]}/{i}.u').read().replace('\r', '')
    t = t[t.index('SMALL PRINT! FOR PUBLIC DOMAIN ETEXTS*Ver'):]
    t = t[t.index('\n'):]
    t = re.split(r'\n\s*Ende dieses Project', t)[0]
    m = list(KAP.finditer(t))
    k = [{'t': f'{x.group(1)} Kapitel', 'p': absaetze(t[x.end():(m[j + 1].start() if j + 1 < len(m) else len(t))])} for j, x in enumerate(m)]
    if not k:
        a = absaetze(t)
        while a and (isinstance(a[0], dict) or len(a[0]) < 120): a.pop(0)
        k = [{'t': 'Bekenntnisse einer schönen Seele', 'p': a}]
    buch.append({'t': f'{["Erstes","Zweites","Drittes","Viertes","Fünftes","Sechstes","Siebentes","Achtes"][i-1]} Buch', 'k': k})
w = sum(len((p if isinstance(p, str) else ' '.join(p['v'])).split()) for b in buch for k in b['k'] for p in k['p'])
print(len(buch), 'Bücher,', sum(len(b['k']) for b in buch), 'Kapitel,', w, 'Wörter')
for b in buch: print(b['t'], len(b['k']), b['k'][0]['p'][0][:70] if isinstance(b['k'][0]['p'][0], str) else b['k'][0]['p'][0])
bad = [p for b in buch for k in b['k'] for p in k['p'] if isinstance(p, str) and (p.count('„') != p.count('“'))]
print('Absätze mit offenen Zeichen:', len(bad))
print([p['v'][:2] for b in buch for k in b['k'] for p in k['p'] if isinstance(p, dict)][:12])
with zipfile.ZipFile(sys.argv[2], 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as f: f.writestr('buch.json', json.dumps({'buch': buch}, ensure_ascii=False, separators=(',', ':')))
# The template is missing large umlauts at the beginning of the sentence and for main words ("gymnastic"). Corrected in the finished package on 25.12.2026; check after a new building.
