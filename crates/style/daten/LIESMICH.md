# Sprachdaten der Stilprüfung

Alle Dateien hier sind eigene Dateien neben dem Programm. `de.sprache` und `en.sprache` stehen unter **CC BY-SA 4.0** und dürfen unter denselben Bedingungen weitergegeben werden. Das Programm selbst fällt nicht darunter.

| Teil | Quelle | Lizenz |
|---|---|---|
| Wortarten Deutsch | Universal Dependencies, UD_German-GSD | CC BY-SA 4.0 |
| Wortarten Englisch | Universal Dependencies, UD_English-EWT | CC BY-SA 4.0 |
| Grundformen | simplemma (Adrien Barbaresi, MIT) mit Listen von Michal Měchura (Open Database License), Wiktionary über kaikki.org (CC BY-SA), FreeLing, spaCy lookups, UniMorph, Wikinflection (CC BY 4.0) | wie angegeben |
| Häufigkeiten | wordfreq (Robyn Speer), unter anderem aus Google Books Ngrams (http://books.google.com/ngrams), Leeds Internet Corpus, Wikipedia, ParaCrawl, OpenSubtitles (http://www.opensubtitles.org/), SUBTLEX (Marc Brysbaert und andere) | CC BY-SA 4.0 |

## Synonyme
| Datei | Quelle | Lizenz |
|---|---|---|
| `de.synonyme` | OpenThesaurus (openthesaurus.de, Daniel Naber und Mitwirkende), Fassung aus der Wörterbuchsammlung von LibreOffice, umgeformt: eine Zeile je Bedeutung, ohne Ober- und Unterbegriffe | LGPL 2.1 |
| `en.synonyme` | WordNet, Copyright Princeton University, Fassung aus der Wörterbuchsammlung von LibreOffice, umgeformt wie oben | WordNet-Lizenz |

Die Dateien sind einfacher Text und lassen sich ersetzen. Neu bauen: `python3 synonyme.py <Ordner mit th_de_DE_v2.dat und th_en_US_v2.dat>`

## Grammatik
| Datei | Quelle | Lizenz |
|---|---|---|
| `de_rules.bin`, `de_tokenizer.bin` | Regeln und Wortformen von LanguageTool 5.2 (languagetool.org), übersetzt von nlprule 0.6.4 (github.com/bminixhofer/nlprule, Veröffentlichung 0.6.4) | LGPL 2.1 |

Die Dateien lassen sich durch andere Fassungen von nlprule 0.6.x ersetzen. Quelltext der Regeln: github.com/languagetool-org/languagetool, Übersetzer: github.com/bminixhofer/nlprule.

## Stimmung
| Datei | Quelle | Lizenz |
|---|---|---|
| `de.wertung` | eigene Wortliste, ausgebreitet über die Bedeutungsgruppen von OpenThesaurus (openthesaurus.de) | LGPL 2.1 |
| `en.wertung` | gewöhnliche Wörter aus VADER, Copyright 2016 C.J. Hutto (github.com/cjhutto/vaderSentiment) | MIT |

Je Zeile ein Wort, ein Tabulator und ein Wert von -4 bis 4. Neu bauen: `python3 entwurf/laeden/wertung.py`

## Selbst bauen
1. `pip install simplemma wordfreq msgpack`
2. Die sechs Dateien `de_gsd-ud-{train,dev,test}.conllu` und `en_ewt-ud-{train,dev,test}.conllu` von github.com/UniversalDependencies in einen Ordner legen
3. `python3 crates/style/daten/vorbereiten.py <Ordner>`
4. `cargo run --release -p suite-style --example sprachdaten -- <Ordner> crates/style/daten`
5. Messen: `cargo run --release -p suite-style --example baumbank -- <Ordner>`
