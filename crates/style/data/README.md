# Language data for style checks

The application loads these data files separately. The **CC BY-SA 4.0** terms for `de.language` and `en.language` apply to redistribution of these files under the same terms. They do not cover the application itself.

| Component | Source | License |
|---|---|---|
| German part-of-speech tags | Universal Dependencies, UD_German-GSD | CC BY-SA 4.0 |
| English part-of-speech tags | Universal Dependencies, UD_English-EWT | CC BY-SA 4.0 |
| Lemmas | simplemma (Adrien Barbaresi, MIT), lists by Michal Měchura (Open Database License), Wiktionary via kaikki.org (CC BY-SA), FreeLing, spaCy lookups, UniMorph, Wikinflection (CC BY 4.0) | As indicated |
| Frequencies | wordfreq (Robyn Speer), including Google Books Ngrams (http://books.google.com/ngrams), Leeds Internet Corpus, Wikipedia, ParaCrawl, OpenSubtitles (http://www.opensubtitles.org/), SUBTLEX (Marc Brysbaert and others) | CC BY-SA 4.0 |

## Synonyms

| File | Source | License |
|---|---|---|
| `de.synonyms` | OpenThesaurus (openthesaurus.de, Daniel Naber and contributors), from the LibreOffice dictionary collection, converted to one sense per line without broader or narrower terms | LGPL 2.1 |
| `en.synonyms` | WordNet, Copyright Princeton University, from the LibreOffice dictionary collection, converted as above | WordNet License |

To replace these plain-text files, run `python3 synonyms.py <directory>` with a directory containing th_de_DE_v2.dat and th_en_US_v2.dat.

## Grammar

`de_rules.bin` and `de_tokenizer.bin` contain rules and word forms from LanguageTool 5.2 (languagetool.org), compiled by nlprule 0.6.4 and distributed under LGPL 2.1. You can substitute other nlprule 0.6.x builds. See [rules](https://github.com/languagetool-org/languagetool) and [compiler](https://github.com/bminixhofer/nlprule).

## Sentiment

| File | Source | License |
|---|---|---|
| `de.sentiment` | Original word list expanded using OpenThesaurus synonym groups (openthesaurus.de) | LGPL 2.1 |
| `en.sentiment` | Common words from VADER, Copyright 2016 C.J. Hutto (github.com/cjhutto/vaderSentiment) | MIT |

Each line contains a word, a tab and a score from −4 to 4. Rebuild with `python3 resources/catalogs/sentiment.py`.

## Build the language data

1. Run `pip install simplemma wordfreq msgpack`.
2. Collect the six files `de_gsd-ud-{train,dev,test}.conllu` and `en_ewt-ud-{train,dev,test}.conllu` from github.com/UniversalDependencies in one directory.
3. Run `python3 crates/style/data/prepare.py <directory>`.
4. Run `cargo run --release -p suite-style --example language_data -- <directory> crates/style/data`.
5. Measure accuracy with `cargo run --release -p suite-style --example treebank -- <directory>`.
