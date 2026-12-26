/** Projektarten und Plotmodelle. Prozentangaben sind übliche Richtwerte. */
export type Beat = { t: string; at: number; d: string };
export type Model = { id: string; name: string; group: string; beats: Beat[] };
const b = (s: string): Beat[] => s.trim().split('\n').map((l) => { const [at, t, d] = l.split('|').map((x) => x.trim()); return { at: +at, t, d: d ?? '' }; });
export const MODELS: Model[] = [
  { id: 'dreiakter', name: 'Drei Akte', group: 'Klassisch', beats: b(`0|Ausgangslage|Welt, Hauptfigur und was ihr fehlt
12|Auslösendes Ereignis|Etwas stört das Gleichgewicht
25|Erster Wendepunkt|Die Figur lässt sich ein, kein Zurück
37|Erste Zuspitzung|Der Gegner zeigt seine Stärke
50|Mittelpunkt|Sieg oder Niederlage, alles sieht anders aus
62|Zweite Zuspitzung|Der Druck steigt, Verbündete wanken
75|Zweiter Wendepunkt|Tiefster Punkt, dann ein neuer Weg
90|Höhepunkt|Die entscheidende Auseinandersetzung
98|Auflösung|Die neue Lage`) },
  { id: 'fuenfakter', name: 'Fünf Akte (Freytag)', group: 'Klassisch', beats: b(`0|Exposition|Ort, Zeit, Figuren, Konflikt im Keim
20|Steigende Handlung|Erregendes Moment, Verwicklungen
45|Höhepunkt|Umschlag des Schicksals
65|Fallende Handlung|Verzögerung, letzte Hoffnung
88|Katastrophe oder Lösung|Untergang oder Versöhnung`) },
  { id: 'heldenreise', name: 'Heldenreise', group: 'Klassisch', beats: b(`0|Gewohnte Welt|Alltag vor dem Abenteuer
8|Ruf des Abenteuers|Eine Aufgabe tritt heran
13|Weigerung|Zweifel und Angst
18|Begegnung mit dem Mentor|Rat, Übung, Geschenk
25|Überschreiten der Schwelle|Eintritt in die fremde Welt
35|Prüfungen, Verbündete, Feinde|Regeln der neuen Welt lernen
47|Vordringen zur tiefsten Höhle|Vorbereitung auf das Schwerste
53|Entscheidende Prüfung|Begegnung mit dem Tod
62|Belohnung|Der Schatz, das Wissen
72|Rückweg|Verfolgung, neue Dringlichkeit
87|Auferstehung|Letzte Prüfung, Verwandlung
96|Rückkehr mit dem Elixier|Nutzen für die Gemeinschaft`) },
  { id: 'heldinnenreise', name: 'Reise der Heldin', group: 'Klassisch', beats: b(`0|Abkehr vom Weiblichen|Bruch mit der Herkunft
12|Identifikation mit dem Männlichen|Anpassung, Verbündete suchen
25|Weg der Prüfungen|Drachen und Ungeheuer
38|Scheinbarer Erfolg|Das Ziel ist erreicht und bleibt leer
50|Erwachen innerer Dürre|Etwas Wesentliches fehlt
60|Abstieg|Dunkelheit, Begegnung mit sich
72|Sehnsucht nach Verbindung|Rückwendung zum Verlorenen
82|Heilung der Mutter-Tochter-Wunde|Versöhnung mit der Herkunft
90|Heilung des Männlichen|Neues Verhältnis zur Stärke
97|Vereinigung|Beide Seiten werden eins`) },
  { id: 'fuenfzehn', name: 'Fünfzehn Stationen', group: 'Klassisch', beats: b(`0|Eröffnungsbild|Momentaufnahme vor der Veränderung
5|Thema klingt an|Jemand sagt, worum es wirklich geht
7|Einrichtung|Die Welt und ihre Mängel
10|Auslöser|Nichts bleibt, wie es war
14|Zögern|Soll ich es wagen?
20|Aufbruch|Bewusste Entscheidung
22|Zweite Geschichte|Oft eine Beziehung, trägt das Thema
33|Versprechen der Geschichte|Das, wofür man das Buch gekauft hat
50|Mittelpunkt|Falscher Sieg oder falsche Niederlage
62|Schlinge zieht sich zu|Druck von außen, Risse innen
75|Alles verloren|Hauch des Todes
78|Dunkle Nacht der Seele|Trauer, dann ein Gedanke
80|Aufbruch ins Finale|Die Lösung verbindet beide Geschichten
92|Finale|Der Plan, das Scheitern, der Sieg
99|Schlussbild|Spiegel des Anfangs`) },
  { id: 'sieben', name: 'Sieben Punkte', group: 'Klassisch', beats: b(`0|Haken|Das Gegenteil des Endes
20|Wendepunkt 1|Der Konflikt beginnt
35|Kneifzange 1|Druck durch den Gegner
50|Mittelpunkt|Von Reaktion zu Handlung
65|Kneifzange 2|Der größte Verlust
80|Wendepunkt 2|Das letzte fehlende Stück
95|Auflösung|Das Ziel ist erreicht oder verfehlt`) },
  { id: 'kishotenketsu', name: 'Kishōtenketsu (vier Teile, ohne Gegner)', group: 'Klassisch', beats: b(`0|Ki: Einführung|Figuren und Ort
25|Shō: Entwicklung|Vertiefung ohne große Störung
50|Ten: Wendung|Etwas Unerwartetes, scheinbar ohne Bezug
80|Ketsu: Zusammenführung|Wendung und Anfang ergeben ein Ganzes`) },
  { id: 'schneeflocke', name: 'Schneeflocke', group: 'Arbeitsweise', beats: b(`0|Ein Satz|Die Geschichte in höchstens 15 Wörtern
10|Ein Absatz|Anfang, drei Katastrophen, Ende
20|Figurenblätter|Ziel, Hindernis, Einsicht je Figur
35|Eine Seite|Jeder Satz wird ein Absatz
50|Figurengeschichten|Die Handlung aus Sicht jeder Figur
65|Vier Seiten|Jeder Absatz wird eine Seite
80|Szenenliste|Alle Szenen mit Perspektive
95|Rohfassung|Jetzt schreiben`) },
  { id: 'rueckwaerts', name: 'Vom Ende her', group: 'Arbeitsweise', beats: b(`100|Ende|Was ist am Schluss wahr?
75|Tiefpunkt|Was muss davor zerbrechen?
50|Einsicht|Wann ahnt die Figur es?
25|Entscheidung|Womit beginnt der Weg dahin?
0|Anfang|Welcher Mensch glaubt noch das Gegenteil?`) },
  { id: 'krimi', name: 'Krimi: Ermittlung', group: 'Genre', beats: b(`0|Tat oder Fund|Die Leiche, das Verschwinden
6|Ermittlerfigur|Warum gerade sie?
12|Erste Befragungen|Verdächtige und ihre Lügen
25|Falsche Fährte|Alles spricht für die falsche Person
37|Zweite Tat|Die bisherige Theorie bricht zusammen
50|Neue Sicht|Ein Detail bekommt eine andere Bedeutung
62|Persönlicher Einsatz|Der Fall trifft die Ermittlerfigur
75|Sackgasse|Fall entzogen oder Beweis verloren
82|Schlüsselhinweis|War die ganze Zeit sichtbar
92|Überführung|Konfrontation und Beweis
98|Nachklang|Was die Wahrheit gekostet hat`) },
  { id: 'cosy', name: 'Wohlfühlkrimi', group: 'Genre', beats: b(`0|Idylle|Ort, Laden, Gemeinschaft
10|Mord stört die Ruhe|Opfer mit vielen Feinden
20|Amateur ermittelt|Persönlicher Grund
40|Gerede und Geheimnisse|Drei Verdächtige
55|Verdacht trifft Freunde|Vertrauen wankt
75|Gefahr|Der Täter wird nervös
90|Falle|Auflösung vor Publikum
98|Fest|Die Ordnung kehrt zurück`) },
  { id: 'thriller', name: 'Thriller: tickende Uhr', group: 'Genre', beats: b(`0|Bedrohung sichtbar|Leser weiß mehr als die Figur
10|Hineingezogen|Die Uhr beginnt zu ticken
25|Flucht nach vorn|Keine Hilfe von oben
40|Verrat|Jemand spielt falsch
50|Wahres Ausmaß|Es geht um viel mehr
65|Verfolgte|Gejagt von beiden Seiten
75|Verlust|Der wichtigste Mensch in Gefahr
85|Höhle des Löwen|Alles auf eine Karte
95|Letzte Sekunden|Entscheidung unter Zeitdruck
99|Atemholen|Oder eine letzte Drehung`) },
  { id: 'liebe', name: 'Liebesroman', group: 'Genre', beats: b(`0|Sie fehlt etwas|Leben vor der Begegnung
8|Erste Begegnung|Funken oder Abneigung
15|Kein Entkommen|Umstände zwingen sie zusammen
30|Nähe wächst|Erste Verletzlichkeit
40|Erster Kuss|Die Regeln ändern sich
50|Höhe des Glücks|Es könnte gut gehen
62|Zweifel|Alte Wunden melden sich
75|Trennung|Beide verlieren
85|Einsicht|Wer muss sich ändern?
92|Großer Schritt|Beweis der Liebe
98|Zusammen|Glücklich, vorerst oder für immer`) },
  { id: 'fantasy', name: 'Fantasy-Quest', group: 'Genre', beats: b(`0|Kleine Welt|Dorf, Herkunft, Unwissen
10|Zeichen|Magie bricht ein
20|Gefährten|Die Gruppe findet sich
33|Erste Prüfung der Magie|Sie hat ihren Preis
50|Offenbarung|Herkunft oder Lüge
62|Die Gruppe zerbricht|Getrennte Wege
75|Fall der Hoffnung|Der Feind siegt
88|Schlacht|Außen und innen zugleich
97|Neue Ordnung|Was verloren bleibt`) },
  { id: 'horror', name: 'Horror', group: 'Genre', beats: b(`0|Normalität mit Riss|Ein Detail stimmt nicht
12|Warnung ignoriert|Vernünftige Erklärungen
25|Erster Beweis|Es ist wirklich da
40|Isolation|Niemand glaubt es, kein Weg hinaus
55|Regeln des Bösen|Ein Fehler kostet ein Leben
75|Fluchtversuch scheitert|Es wusste es vorher
90|Konfrontation|Opfer nötig
98|Nachbild|Es ist nicht vorbei`) },
  { id: 'scifi', name: 'Science-Fiction: Gedankenexperiment', group: 'Genre', beats: b(`0|Welt mit einer Änderung|Was wäre, wenn?
15|Nutzen|Die Änderung hilft
30|Nebenwirkung|Sie hat eine Kehrseite
50|Systemfrage|Wer verdient daran?
70|Kipppunkt|Es gerät außer Kontrolle
88|Entscheidung|Zurück oder weiter?
97|Neue Normalität|Antwort auf die Frage`) },
  { id: 'historisch', name: 'Historischer Roman', group: 'Genre', beats: b(`0|Zeitbild|Ein Leben im Schatten der Geschichte
15|Ereignis greift ein|Geschichte klopft an die Tür
35|Zwischen den Seiten|Loyalität gegen Gewissen
50|Belegtes Ereignis|Schauplatz der echten Geschichte
70|Preis|Verlust durch die Verhältnisse
88|Eigener Weg|Kleiner Sieg im großen Lauf
97|Nachhall|Was davon blieb`) },
  { id: 'entwicklung', name: 'Entwicklungsroman', group: 'Genre', beats: b(`0|Kindheit und Enge|Prägungen
18|Aufbruch|Stadt, Schule, Fremde
35|Verführungen|Falsche Vorbilder
50|Scheitern|Der erste Traum zerbricht
65|Lehrjahre|Arbeit, Liebe, Verlust
82|Rückkehr|Heimat mit neuen Augen
95|Eigene Stimme|Die Figur weiß, wer sie ist`) },
  { id: 'familie', name: 'Familiensaga (drei Generationen)', group: 'Genre', beats: b(`0|Gründung|Haus, Firma, Schuld
20|Das Geheimnis|Wird begraben
33|Zweite Generation|Rebellion
50|Bruch|Krieg, Bankrott, Tod
66|Dritte Generation|Fragen werden gestellt
85|Enthüllung|Das Geheimnis kommt ans Licht
96|Erbe|Was weitergegeben wird`) },
  { id: 'kinderbuch', name: 'Kinderbuch', group: 'Genre', beats: b(`0|Ein Wunsch|Einfach und stark
15|Ein Problem|Das Kind muss selbst handeln
30|Erster Versuch|Geht lustig schief
50|Zweiter Versuch|Geht schlimmer schief
70|Fast aufgeben|Ein Freund hilft
85|Dritter Versuch|Eigene Idee
96|Zuhause|Geborgenheit`) },
  { id: 'kurzgeschichte', name: 'Kurzgeschichte', group: 'Kurz', beats: b(`0|Mitten hinein|Kein Vorlauf
30|Störung|Ein Augenblick kippt
65|Verdichtung|Alles läuft auf einen Punkt
90|Offenes Ende|Der Leser denkt weiter`) },
  { id: 'novelle', name: 'Novelle', group: 'Kurz', beats: b(`0|Rahmen|Wer erzählt, und warum
15|Unerhörte Begebenheit|Das Ungewöhnliche geschieht
40|Dingsymbol|Ein Gegenstand trägt die Bedeutung
60|Wendepunkt|Zufall oder Schicksal
90|Schluss des Rahmens|Folgen für die Erzählenden`) },
  { id: 'drehbuch', name: 'Drehbuch, 110 Seiten', group: 'Drehbuch', beats: b(`0|Erstes Bild|Seite 1
11|Auslöser|Seite 12
23|Ende Akt 1|Seite 25
34|Kneifzange 1|Seite 37
50|Mittelpunkt|Seite 55
68|Kneifzange 2|Seite 75
77|Ende Akt 2|Seite 85
91|Höhepunkt|Seite 100
98|Letztes Bild|Seite 108`) },
  { id: 'serie', name: 'Serienfolge, 45 Minuten', group: 'Drehbuch', beats: b(`0|Vorspannszene|Haken vor dem Titel
10|Akt 1: A-, B- und C-Handlung|Alle Stränge setzen
30|Akt 2: Verwicklung|Erste Lösung scheitert
52|Akt 3: Wende|Neue Information
72|Akt 4: Zuspitzung|Stränge treffen sich
90|Akt 5: Auflösung|Fall gelöst, Bogen offen
98|Abschlussbild|Haken zur nächsten Folge`) },
  { id: 'sachbuch', name: 'Sachbuch: Problem und Lösung', group: 'Sachbuch', beats: b(`0|Versprechen|Was kann ich danach?
10|Problem|Warum es bisher nicht klappt
25|Grundlagen|Das nötige Wissen
45|Methode|Schritt für Schritt
70|Beispiele|Menschen, die es getan haben
85|Hindernisse|Häufige Fehler
95|Umsetzung|Plan für den ersten Monat`) },
  { id: 'erzaehlsachbuch', name: 'Erzählendes Sachbuch', group: 'Sachbuch', beats: b(`0|Szene|Ein Mensch in einem Moment
12|Frage|Wie konnte es dazu kommen?
30|Spurensuche|Archive, Orte, Zeugen
50|Größerer Zusammenhang|Zahlen und Geschichte
70|Widerspruch|Die einfache Antwort stimmt nicht
90|Rückkehr zur Szene|Jetzt verstehen wir sie`) },
  { id: 'memoir', name: 'Autobiografie', group: 'Sachbuch', beats: b(`0|Schlüsselmoment|Der Tag, an dem es kippte
15|Herkunft|Wer ich war
40|Kampf|Was ich versuchte
60|Tiefpunkt|Was es kostete
80|Wendung|Wer oder was half
95|Heute|Was ich jetzt weiß`) },
  { id: 'dissertation', name: 'Wissenschaftliche Arbeit', group: 'Sachbuch', beats: b(`0|Einleitung|Frage, Relevanz, Aufbau
10|Stand der Forschung|Lücke zeigen
25|Theorie|Begriffe und Modell
40|Methode|Vorgehen und Daten
55|Ergebnisse|Befunde ohne Deutung
75|Diskussion|Deutung, Grenzen
92|Fazit|Antwort und Ausblick`) },
];
type T = { kind: string; title: string; extra?: any; children?: T[] };
const sc = (title: string, synopsis = '', text = ''): T => ({ kind: 'scene', title, extra: synopsis ? { synopsis } : {}, ...(text ? { text } : {}) });
const ch = (title: string, children: T[], extra = {}): T => ({ kind: 'chapter', title, extra, children });
/** Projektarten für den Startbildschirm. */
export const KINDS: { id: string; name: string; hint: string; model?: string; hide?: string[]; make: () => T[] }[] = [
  { id: 'roman', name: 'Roman', hint: 'Kapitel und Szenen', model: 'dreiakter', make: () => [ch('Kapitel 1', [sc('Erste Szene')])] },
  { id: 'kurz', name: 'Erzählung', hint: 'Ein Text, wenige Szenen', hide: ['zeit', 'tafel'], model: 'kurzgeschichte', make: () => [ch('Erzählung', [sc('Anfang'), sc('Mitte'), sc('Schluss')], { hide_title: true, numbered: false })] },
  { id: 'sachbuch', name: 'Sachbuch', hint: 'Mit Vorwort, Quellen und Register', hide: ['zeit', 'plot'], model: 'sachbuch', make: () => [{ kind: 'front', title: 'Vorwort' }, ch('Einleitung', [sc('Worum es geht')]), ch('Grundlagen', [sc('Erster Abschnitt')]), { kind: 'back', title: 'Dank' }] },
  { id: 'wissenschaft', name: 'Wissenschaftliche Arbeit', hint: 'Belege, Literatur, Abbildungen', hide: ['zeit', 'plot', 'tafel', 'codex'], model: 'dissertation', make: () => ['Einleitung', 'Stand der Forschung', 'Methode', 'Ergebnisse', 'Diskussion', 'Fazit'].map((x) => ch(x, [sc(x)])) },
  { id: 'gedichte', name: 'Gedichtband', hint: 'Ein Gedicht je Seite', hide: ['zeit', 'plot', 'codex', 'tafel'], make: () => [ch('Erstes Gedicht', [sc('Erstes Gedicht')], { numbered: false })] },
  { id: 'drehbuch', name: 'Drehbuch', hint: 'Szenenüberschrift, Figur, Dialog', model: 'drehbuch', make: () => [ch('Akt 1', [sc('INNEN. KÜCHE – NACHT')])] },
];
