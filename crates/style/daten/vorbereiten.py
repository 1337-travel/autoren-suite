#!/usr/bin/env python3
"""Erster Schritt der Sprachdaten: Grundformen und Häufigkeiten als Textdateien.
Braucht: pip install simplemma wordfreq msgpack; Baumbanken UD_German-GSD und UD_English-EWT (.conllu) im Zielordner.
Aufruf: vorbereiten.py <Ordner>. Danach: cargo run --release --example sprachdaten -- <Ordner> <Ziel>"""
import gzip, sys, math, collections, os
import msgpack, simplemma, wordfreq
from simplemma.strategies.dictionaries.dictionary_factory import _load_dictionary_from_disk as laden
Z = sys.argv[1]
W = os.path.join(os.path.dirname(wordfreq.__file__), 'data')
for l in ('de', 'en'):
    raw = msgpack.unpackb(gzip.open(f'{W}/large_{l}.msgpack.gz').read(), strict_map_key=False)
    # Gruppe i enthält Wörter mit der Häufigkeit 10^(-i/100)
    fr = {w: 10 ** (-i / 100) for i, b in enumerate(raw[1:]) for w in b}
    d = {k.decode(): v.decode() for k, v in laden(l).items()}
    # Nur Formen behalten, deren Wort in echtem Text vorkommt, oder die kurz genug sind, um nützlich zu sein
    keep = {k: v for k, v in d.items() if k.casefold() in fr and all(c.isalpha() or c in "-'’" for c in k)}
    lem = collections.Counter()
    low = {}
    for k, v in sorted(keep.items(), key=lambda x: 'ß' not in x[0]):
        low.setdefault(k.casefold(), v)  # wordfreq schreibt ss statt ß
    for w, p in fr.items():
        if not all(c.isalpha() or c in "-'’" for c in w): continue
        lem[(low.get(w) or w).lower()] += p
    with open(f'{Z}/{l}.lemma.tsv', 'w') as f:
        for k in sorted(keep, key=lambda x: x.encode()): f.write(f'{k}\t{keep[k]}\n')
    with open(f'{Z}/{l}.freq.tsv', 'w') as f:
        for k in sorted(lem, key=lambda x: x.encode()):
            z = round((math.log10(lem[k]) + 9) * 100)
            if z >= 150: f.write(f'{k}\t{z}\n')
    print(l, len(keep), 'Formen,', sum(1 for _ in open(f'{Z}/{l}.freq.tsv')), 'Grundformen mit Häufigkeit')
