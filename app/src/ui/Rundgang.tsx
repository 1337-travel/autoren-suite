import { ArrowLeft, ArrowRight, ListTree, PartyPopper, Volume2, VolumeX, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { hush, tell, useBuiltin } from '../editor/tts';
import { getLang, t } from '../i18n';
import { get, manuscript, scenes, set, setPrefs, useStore, type State } from '../store';
import { openTour } from '../tour';
import { IB } from './kit';

/** Der Rundgang führt durch alle Funktionen, am echten Programm und mit einem ausgefüllten Beispielbuch.
 *  Er steht als Karte daneben und hält nichts auf: Man kann jederzeit alles anklicken. */
type Halt = { g: string; h: string; x: string; tu?: string; at?: string; s?: Partial<State>; p?: Record<string, unknown>; m?: { name: string; data?: any }; sz?: number; /** ganzes Buch auswählen */ buch?: boolean; klick?: string; danach?: () => void };
const tab = (n: number) => `main .ansicht-kopf .reiter button:nth-child(${n})`;
export const HALTE: Halt[] = [
  { g: 'Anfangen', h: 'Willkommen im Beispielbuch', x: 'Das ist „Die Uhrmacherin“, eine kleine Geschichte zum Üben. Darin ist schon alles ausgefüllt, damit du jede Funktion in Aktion siehst. Du kannst nichts kaputt machen.', tu: 'Klick auf „Weiter“. Du darfst zwischendurch alles anfassen, der Rundgang wartet.', s: { view: 'schreiben' }, sz: 0 },
  { g: 'Anfangen', h: 'Vier Schritte bis zum Buch', x: 'Oben stehen Planen, Schreiben, Überarbeiten und Veröffentlichen. Links siehst du immer nur die Werkzeuge, die zum Schritt passen.', at: '.schritte', s: { view: 'schreiben' } },
  { g: 'Anfangen', h: 'Kapitel und Szenen', x: 'Links steht dein Buch als Gliederung. Ein Kapitel enthält Szenen, und geschrieben wird immer in einer Szene. Die Zahl dahinter sind die Wörter.', tu: 'Klick auf ein Kapitel, dann liest du alle Szenen darin am Stück.', at: '.baum', s: { view: 'schreiben' }, sz: 0 },
  { g: 'Anfangen', h: 'Zurück zu allen Büchern', x: 'Das kleine Haus ganz links bringt dich zur Startseite mit allen Büchern. Dein Buch wird dabei gesichert.', at: '.kopf button', s: { view: 'schreiben' } },
  { g: 'Anfangen', h: 'Alles finden', x: 'Dieses Feld kennt Szenen, Figuren, Befehle, Einstellungen und die Hilfe.', tu: 'Drück Strg+K und tipp „Umschlag“ ein. Mit Esc kommst du zurück.', at: '.suchfeld' },
  { g: 'Planen', h: 'Dein Plan', x: 'Das Programm schaut selbst in dein Buch und zeigt, was fertig ist, was fehlt und was als Nächstes dran ist. Eigene Aufgaben schreibst du dazu.', tu: 'Klick auf einen Punkt. Du landest genau dort, wo etwas zu tun ist.', at: '.alsnaechstes', s: { view: 'plan' } },
  { g: 'Planen', h: 'Karten', x: 'Jede Szene ist eine Karteikarte mit einer kurzen Zusammenfassung. Ziehst du eine Karte an eine andere Stelle, ordnet sich das Buch mit.', tu: 'Zieh eine Karte. Strg+Alt+Z macht es wieder rückgängig.', at: '.karten', s: { view: 'karten' }, sz: 0 },
  { g: 'Planen', h: 'Gliederung', x: 'Dieselben Szenen als Tabelle: Status, Perspektive, Wörter und eigene Spalten. In diesem Buch gibt es eine eigene Spalte für das Wetter.', tu: 'Klick auf „Spalten“ und blende etwas ein oder aus.', at: 'main .tabelle', s: { view: 'gliederung' }, buch: true },
  { g: 'Planen', h: 'Handlungsstränge', x: 'Fast jedes Buch erzählt mehrere Geschichten zugleich. Jede bekommt hier eine Zeile, jede Szene eine Spalte. So siehst du, welche Geschichte wo weitergeht und welche zu lange verschwindet, wie Pauls Versprechen.', tu: 'Klick in ein leeres Feld und schreib, was dort passiert. Mit „Neuer Strang“ beginnst du eine weitere Geschichte.', at: '.straenge', s: { view: 'plot' }, p: { plotAnsicht: 'matrix' } },
  { g: 'Planen', h: 'Stationen', x: 'Fast dreißig Plotmodelle sind dabei, von den drei Akten bis zur Heldenreise. Hier siehst du, welche Szene welche Station trägt und ob sie an der richtigen Stelle im Buch liegt.', tu: 'Ordne einer Station eine Szene zu.', at: 'main .ansicht', s: { view: 'plot' }, p: { plotAnsicht: 'stationen' } },
  { g: 'Planen', h: 'Spannungskurve', x: 'Du stellst bei jeder Szene ein, wie spannend sie ist und wie sie sich anfühlt. Daraus entsteht die Kurve deines Buchs.', tu: 'Schieb einen der Regler und schau, wie sich die Linie bewegt.', at: '.kurvenfeld', s: { view: 'plot' }, p: { plotAnsicht: 'kurve' } },
  { g: 'Planen', h: 'Wer kommt wo vor', x: 'Das Programm erkennt die Namen aus deinem Codex im Text. Hier siehst du, wer in welcher Szene auftritt und wer zu lange fehlt.', at: '.raster', s: { view: 'plot' }, p: { plotAnsicht: 'figuren', auftritteArt: 'figur' } },
  { g: 'Planen', h: 'Zeitleiste', x: 'Hier steht alles so, wie es in der Geschichte wirklich passiert. Die Rückblenden aus dem Jahr 2010 rutschen von selbst nach vorn. Was in keiner Szene steht, trägst du als Ereignis ein.', tu: 'Zieh eine Karte auf einen anderen Tag, oder klick auf das Plus in einem Feld.', at: '.zeitstrahl', s: { view: 'zeit' }, p: { zeitSpur: 'pov', zeitAnsicht: 'leiste' } },
  { g: 'Planen', h: 'Codex', x: 'Das Gedächtnis deines Buchs: Figuren, Orte und Dinge. Aus dem Geburtstag rechnet das Programm aus, wie alt Greta in jeder Szene ist.', tu: 'Klick links auf eine andere Figur. Ganz unten steht, in welchen Szenen sie vorkommt.', at: 'main .zwei', s: { view: 'codex' }, p: { codexAnsicht: 'liste' }, danach: () => dispatchEvent(new CustomEvent('codex', { detail: 'greta' })) },
  { g: 'Planen', h: 'Ein Bild für jede Figur', x: 'Über 500 gezeichnete Bilder sind dabei: Menschen, Wesen, Orte und Gegenstände. Bei Figuren änderst du Haut, Haare und Hintergrund. Ein eigenes Bild geht auch.', tu: 'Probier ein paar aus. „Abbrechen“ lässt alles, wie es war.', at: '.fenster', s: { view: 'codex' }, p: { codexAnsicht: 'liste' }, m: { name: 'bild', data: { id: 'greta' } } },
  { g: 'Planen', h: 'Beziehungen', x: 'Wer hängt mit wem zusammen? Zieh von einem blauen Punkt zu einer anderen Figur, dann entsteht eine neue Verbindung. Oben kannst du auch auf den Stammbaum umschalten.', at: '.react-flow', s: { view: 'codex' }, p: { codexAnsicht: 'netz' } },
  { g: 'Planen', h: 'Namen finden', x: 'Dir fehlt ein Name? Hier gibt es Vorschläge nach Herkunft und Zeit. Klingt einer wie eine Figur, die es schon gibt, sagt das Programm Bescheid.', tu: 'Klick auf „Andere Namen“. Ein Klick auf einen Namen würde ihn in den Codex eintragen.', at: '.fenster', s: { view: 'codex' }, p: { codexAnsicht: 'liste' }, m: { name: 'namen' } },
  { g: 'Planen', h: 'Tafel', x: 'Platz für Landkarten, Mindmaps und Pinnwände. Du fängst mit einer fertigen Vorlage an oder mit einem leeren Blatt. Beim Figurennetz und bei der Szenenwand bleiben die Karten mit dem Buch verbunden.', at: '.tafeluebersicht', s: { view: 'tafel' }, danach: () => dispatchEvent(new Event('uebersicht')) },
  { g: 'Planen', h: 'Eine Landkarte bauen', x: 'So sieht die Gegend um den Marienhof aus. Rechts liegen die Bausteine: Berge, Wälder, Straßen, Burgen, Figuren und Drachen.', tu: 'Zieh einen Baustein auf die Karte. Über „Alle Tafeln“ kommst du zurück.', at: '.tafelfeld', s: { view: 'tafel' }, klick: '.tafelkarte button' },
  { g: 'Planen', h: 'Recherche', x: 'Hier liegen Notizen, Webseiten, PDF-Dateien und Bilder. Material kannst du an eine Szene heften, dann liegt es beim Schreiben daneben.', tu: 'Öffne „Taschenuhren, Aufbau“. Oben links kommst du zurück zur Übersicht.', at: '.material-feld', s: { view: 'recherche', focus: null, sel: [] } },
  { g: 'Planen', h: 'Ziele', x: 'Wie viele Wörter, bis wann, und an welchen Tagen schreibst du nicht? Daraus rechnet das Programm jeden Tag neu aus, was heute dran ist.', at: 'main .ansicht', s: { view: 'fortschritt' } },
  { g: 'Schreiben', h: 'Dein Blatt', x: 'Tipp einfach los, gespeichert wird von selbst. Gerade Anführungszeichen werden zu richtigen, zwei Bindestriche zum Gedankenstrich. Mit Strg+Eingabe beginnt die nächste Szene.', tu: 'Klick in den Text und schreib einen Satz.', at: '.blatt', s: { view: 'schreiben', inspector: 'karte' }, sz: 0 },
  { g: 'Schreiben', h: 'Echte Buchseiten', x: 'Die kleinen Zahlen am Rand zeigen, wo im gedruckten Buch eine neue Seite beginnt. Unten steht, wie viele Seiten dein Buch hat. Das ist nicht geschätzt: Das Programm setzt das Buch im Hintergrund wirklich.', tu: 'Klick unten auf die Seitenzahl des Buchs und vergleich verschiedene Größen.', at: '.fuss', s: { view: 'schreiben' }, sz: 0 },
  { g: 'Schreiben', h: 'Papier und Schrift', x: 'Schreib auf Büttenpapier, im Notizbuch oder mit der Schreibmaschine bei Lampenlicht. Papier, Tisch, Tinte und Schrift stellst du auch einzeln ein.', tu: 'Nimm „Schreibmaschine bei Lampenlicht“. Mit „Roman“ kommst du wieder zurück.', at: '.schublade', s: { view: 'schreiben' }, sz: 0, m: { name: 'papier' } },
  { g: 'Schreiben', h: 'Karteikarte', x: 'Rechts neben dem Text steht alles zur Szene: worum es geht, wer erzählt, wo und wann sie spielt, wie spannend sie ist.', at: '.inspektor', s: { view: 'schreiben', inspector: 'karte' }, sz: 3 },
  { g: 'Schreiben', h: 'In dieser Szene', x: 'Wer kommt vor, wie alt ist die Figur gerade, was steht über sie schon fest? Dazu der Ort, das angeheftete Material und was davor und danach passiert.', tu: 'Klick auf die Notiz unter „Material zu dieser Szene“. Sie öffnet sich neben dem Text.', at: '.inspektor', s: { view: 'schreiben', inspector: 'blick' }, sz: 3 },
  { g: 'Schreiben', h: 'Notizen und Aufgaben', x: 'Was dir einfällt, schreibst du hier auf: zur Szene, zum Kapitel oder zum ganzen Buch. Notizen erscheinen nie im Buch.', at: '.inspektor', s: { view: 'schreiben', inspector: 'notizen' }, sz: 0 },
  { g: 'Schreiben', h: 'Offene Stellen', x: 'Dir fehlt ein Straßenname? Merk dir die Stelle und schreib weiter. Auch drei Fragezeichen im Text findet das Programm. Mit F8 springst du von einer zur nächsten.', tu: 'Klick rechts auf die offene Stelle.', at: '.inspektor', s: { view: 'schreiben', inspector: 'offen' }, sz: 4 },
  { g: 'Schreiben', h: 'Kommentare', x: 'Anmerkungen von dir, deinem Lektorat oder deinen Testlesern hängen an der Stelle, um die es geht. Du kannst antworten und sie abhaken.', at: '.inspektor', s: { view: 'schreiben', inspector: 'kommentare' }, sz: 1, klick: '.inspektor .kommentar' },
  { g: 'Schreiben', h: 'Vorgeschlagene Änderungen', x: 'Hier hat das Lektorat etwas geändert, aber nur als Vorschlag. Du nimmst ihn an oder lehnst ihn ab.', at: '.inspektor', s: { view: 'schreiben', inspector: 'aenderungen' }, sz: 4 },
  { g: 'Schreiben', h: 'Stände', x: 'Von dieser Szene gibt es eine frühere Fassung. Du legst beide nebeneinander und klickst Absatz für Absatz an, was bleiben soll.', tu: 'Klick bei „Erste Fassung“ auf „Vergleichen“.', at: '.inspektor', s: { view: 'schreiben', inspector: 'staende' }, sz: 3 },
  { g: 'Schreiben', h: 'Synonyme', x: 'Ein Wort kommt zu oft vor? Du siehst andere Wörter, das Gegenteil und wie oft das Wort schon in deinem Buch steht.', tu: 'Klick im Text auf ein Wort und dann rechts auf eins der Synonyme.', at: '.inspektor', s: { view: 'schreiben', inspector: 'synonyme' }, sz: 0 },
  { g: 'Schreiben', h: 'Schreibsprint', x: 'Keine Lust anzufangen? Eine feste Zeit, ein kleines Ziel, und auf Wunsch ist das Löschen so lange aus. Danach siehst du, wie viel du geschafft hast.', at: '.fenster', s: { view: 'schreiben' }, m: { name: 'sprint' } },
  { g: 'Schreiben', h: 'Text aus anderen Programmen', x: 'Du hast schon ein Manuskript? Word, Papyrus, Scrivener und viele andere liest das Programm ein, mit Kapiteln, Notizen und Kommentaren.', at: '.fenster', s: { view: 'schreiben' }, m: { name: 'einlesen' } },
  { g: 'Überarbeiten', h: 'Trägt die Handlung?', x: 'Vom Großen zum Kleinen. Zu jeder Szene gibt es fünf Fragen: Was will die Figur, was steht im Weg, was ändert sich? Bleibt etwas offen, steht es unter „Das fällt auf“.', at: '.handlung', s: { view: 'handlung' }, sz: 0 },
  { g: 'Überarbeiten', h: 'Widersprüche', x: 'Greta hat zuerst grüne Augen und später blaue. Und ein Mittwoch war in Wirklichkeit ein Dienstag. Diese Fehler haben wir versteckt, und das Programm hat sie gefunden.', tu: 'Klick auf einen der Sätze, dann bist du an der Stelle. War es Absicht, klick auf „Stimmt so“.', at: '.funde', s: { view: 'widerspruch' } },
  { g: 'Überarbeiten', h: 'Stilprüfung', x: 'Links steht, was am Stil auffällt, mit dem ganzen Satz und einer Erklärung. Rechts liegt dein Text. Du wählst, ob nur diese Szene, das Kapitel oder das ganze Buch geprüft wird.', tu: 'Klick auf einen Hinweis. Der Text springt an die Stelle.', at: '.stilseite', s: { view: 'stil' }, sz: 0 },
  { g: 'Überarbeiten', h: 'Satz für Satz', x: 'Füllwörter, Wiederholungen, lange Sätze: Du gehst eine Stelle nach der anderen durch. Das sind Hinweise, keine Befehle.', at: '.gang', s: { view: 'stilgang' } },
  { g: 'Überarbeiten', h: 'Fehler', x: 'Rechtschreibung, Grammatik und Kommas prüft dein Rechner allein. In dieser Szene haben wir einen Tippfehler versteckt. Damit das Programm auch seltene Wörter kennt, lädt es einmal ein Wörterbuch, wenn du es erlaubst.', at: '.gang', s: { view: 'fehler' }, sz: 8 },
  { g: 'Überarbeiten', h: 'Anhören', x: 'Dein Ohr findet, was dein Auge übersieht. Die eingebauten Stimmen lesen dir die Szene vor, und der gesprochene Satz leuchtet auf.', tu: 'Klick auf „Szene vorlesen“.', at: '.gang', s: { view: 'anhoeren' }, sz: 0 },
  { g: 'Überarbeiten', h: 'Andere Augen', x: 'Testleser bekommen eine einzige Datei und lesen im Browser. Ein Lektorat arbeitet mit Word. Alles kommt hierher zurück.', at: 'main .ansicht', s: { view: 'augen' } },
  { g: 'Überarbeiten', h: 'Neben anderen Büchern', x: 'Wie lang sind die Sätze, wie viel wird gesprochen? Der helle Bereich zeigt, was in vielen Romanen üblich ist, der Punkt ist dein Buch. Eine Note gibt es nicht.', tu: 'Klick auf eine Zeile, dann steht da, was sie bedeutet.', at: 'main .ansicht', s: { view: 'vergleich', vergleichTab: 'ueberblick' }, klick: tab(1) },
  { g: 'Überarbeiten', h: 'Üben', x: 'Acht kleine Übungen mit Vorbildern und sofortiger Rückmeldung. Bücher zum Vergleichen holst du dir im Bücher-Laden, alles dort ist frei.', at: 'main .ansicht', s: { view: 'vergleich' }, klick: tab(6) },
  { g: 'Überarbeiten', h: 'Alle Berichte', x: 'Häufige Wörter, Stil im Überblick und die Antwort auf die Frage, ob dein Buch fertig ist.', at: 'main .ansicht', s: { view: 'pruefen' }, klick: tab(1) },
  { g: 'Veröffentlichen', h: 'Drei Wege', x: 'Gedruckt, als E-Book oder zum Anhören. Bei jedem Weg steht, was noch fehlt.', at: 'main .ansicht', s: { view: 'ausgabe', seite: 'ueberblick' } },
  { g: 'Veröffentlichen', h: 'Das gedruckte Buch', x: 'So sieht dein Buch gedruckt aus. Es gibt 22 Gestaltungen, und Ränder, Trennungen und Seitenzahlen macht das Programm. Es prüft auch, ob die Druckerei alles annimmt.', tu: 'Klick auf „Alle Gestaltungen ansehen“.', at: 'main', s: { view: 'ausgabe', seite: 'druck' } },
  { g: 'Veröffentlichen', h: 'Der Umschlag', x: '36 Entwürfe, und alle zeigen schon deinen Titel. Danach kannst du Farben, Schrift, Bild und jede Zeile verändern.', tu: 'Klick auf einen Entwurf, der dir gefällt.', at: '.entwuerfe', s: { view: 'ausgabe', seite: 'umschlag' }, klick: tab(1) },
  { g: 'Veröffentlichen', h: 'Klein im Shop', x: 'So klein sehen Leser deinen Umschlag, neben anderen Büchern. Das Programm sagt dir, ob man den Titel dann noch lesen kann.', at: '.shopreihe', s: { view: 'ausgabe', seite: 'umschlag' }, klick: tab(3) },
  { g: 'Veröffentlichen', h: 'Das E-Book', x: 'Hier blätterst du in deinem E-Book, so wie es auf dem Kindle, dem tolino oder dem Handy aussieht.', tu: 'Wechsle das Gerät und mach die Schrift größer.', at: '.geraet-feld', s: { view: 'ausgabe', seite: 'ebook' } },
  { g: 'Veröffentlichen', h: 'Zum Anhören', x: 'Aus demselben Text wird auf Wunsch ein Hörbuch, gelesen von einer der eingebauten Stimmen.', at: 'main .ansicht', s: { view: 'ausgabe', seite: 'hoeren' } },
  { g: 'Veröffentlichen', h: 'Für Lektorat und Verlag', x: 'Word-Datei, Normseiten und ein Exposé, das aus deinen Zusammenfassungen entsteht.', at: 'main .ansicht', s: { view: 'ausgabe', seite: 'word' } },
  { g: 'Veröffentlichen', h: 'Klappentext', x: 'Fünf Fragen helfen dir zum ersten Entwurf. Darunter prüft das Programm Länge, ersten Satz und abgegriffene Wendungen. Hier gibt es schon zwei Fassungen zum Vergleichen.', at: '.werkstatt', s: { view: 'ausgabe', seite: 'klappentext' } },
  { g: 'Veröffentlichen', h: 'Preis und Gewinn', x: 'Was bleibt dir von einem verkauften Buch? Für Amazon rechnet das Programm mit den veröffentlichten Sätzen. Bei anderen trägst du ein, was ihr Rechner sagt.', tu: 'Schieb den Preis unter zehn Euro und schau, was passiert.', at: '.preisfelder', s: { view: 'ausgabe', seite: 'preis' } },
  { g: 'Veröffentlichen', h: 'Metadaten', x: 'Schlagwörter, Kategorien und alles, was Buchhandel und Shops wissen wollen. Rechts steht, was noch fehlt.', at: 'main .ansicht', s: { view: 'ausgabe', seite: 'meta' } },
  { g: 'Gut zu wissen', h: 'Frühere Fassungen', x: 'Alle dreißig Minuten entsteht eine Sicherung, und das Programm prüft sie sofort. Hier holst du jede Szene zurück, auch gelöschte.', at: '.fenster', s: { view: 'schreiben' }, sz: 0, m: { name: 'zurueckholen' } },
  { g: 'Gut zu wissen', h: 'Das Buchmenü', x: 'Hinter dem Buchtitel findest du Einlesen, Sicherung, Buchreihe und die Verbindung zum Handy, mit der du unterwegs liest und Einfälle zurückschickst.', at: '.kopf .name', s: { view: 'schreiben' } },
  { g: 'Gut zu wissen', h: 'Einstellungen', x: 'Aussehen, Bedienhilfen, Tastenkürzel, Sicherung und Datenschutz. Dort steht auch jede Verbindung ins Internet, die das Programm überhaupt aufbauen kann.', at: '.fenster', s: { view: 'schreiben' }, m: { name: 'einstellungen', data: { tab: 'aussehen' } } },
  { g: 'Gut zu wissen', h: 'Wenn du nicht weiterweißt', x: 'Fahr mit der Maus über einen Knopf, dann erklärt er sich. Mit F1 öffnest du die Hilfe, und dort startest du auch diesen Rundgang wieder.', at: '.kopf .rechts', s: { view: 'schreiben' } },
  { g: 'Gut zu wissen', h: 'Jetzt du', x: 'Das war alles. Fang klein an: ein neues Buch, eine Szene, ein paar Sätze. Der Rest kommt mit der Zeit. Viel Freude beim Schreiben!', s: { view: 'schreiben' }, sz: 0 },
];

/** So liest es die Stimme: Tasten und Abkürzungen ausgesprochen. */
const spoken = (x: string) => (getLang() === 'en' ? x.replace(/Ctrl\+/g, 'control, ').replace(/PDF/g, 'P D F') : x.replace(/Strg\+Alt\+/g, 'Steuerung, Alt und ').replace(/Strg\+/g, 'Steuerung und ').replace(/PDF/g, 'P D F').replace(/\bF(\d+)\b/g, 'F $1'));
export function Rundgang() {
  const i = useStore((s) => s.tour);
  const path = useStore((s) => s.path);
  return i === null || i === undefined || !path ? null : <Karte i={Math.min(i, HALTE.length - 1)} />;
}
/** Der sichtbare Teil eines Elements: Was hinter einem Rollrand liegt, zählt nicht. */
function sichtbar(e: HTMLElement): DOMRect {
  const r = e.getBoundingClientRect();
  let [x, y, x2, y2] = [r.left, r.top, r.right, r.bottom];
  for (let p = e.parentElement; p; p = p.parentElement) if (/auto|scroll|hidden/.test(getComputedStyle(p).overflow)) { const q = p.getBoundingClientRect(); x = Math.max(x, q.left); y = Math.max(y, q.top); x2 = Math.min(x2, q.right); y2 = Math.min(y2, q.bottom); }
  return new DOMRect(x, y, Math.max(0, x2 - x), Math.max(0, y2 - y));
}
function Karte({ i }: { i: number }) {
  const h = HALTE[i];
  const loud = useStore((s) => s.prefs.rundgangTon) === true;
  const voice = useBuiltin().ready;
  const [r, setR] = useState<DOMRect | null>(null);
  const [all, setAll] = useState(false);
  const [side, setSide] = useState<'r' | 'l'>('r');
  const go = (n: number) => { if (n >= HALTE.length) return end(true); if (n >= 0) set({ tour: n }); };
  const end = (done = false) => { hush(); set({ tour: null, modal: null }); void setPrefs({ rundgang: done ? null : i }); };
  const next = useRef(go);
  next.current = go;
  useEffect(() => {
    // Erst alles vom vorigen Halt schließen, dann hingehen
    const l = h.sz === undefined ? null : scenes(manuscript(get().binder)?.children ?? []).filter((n) => n.kind === 'scene')[h.sz];
    set({ modal: null, zen: false, ...(h.s ?? {}), ...(l ? { sel: [l.id], focus: l.id } : {}), ...(h.buch ? { sel: [manuscript(get().binder)?.id ?? ''], focus: null } : {}) });
    const a = setTimeout(() => { if (h.m) set({ modal: h.m }); h.danach?.(); if (h.klick) document.querySelector<HTMLElement>(h.klick)?.click(); }, 260);
    void setPrefs({ ...(h.p ?? {}), rundgang: i });
    return () => clearTimeout(a);
  }, [i]); // eslint-disable-line
  useEffect(() => {
    const f = () => { const e = h.at ? [...document.querySelectorAll<HTMLElement>(h.at)].find((x) => x.getBoundingClientRect().height > 4) : null; const b = e ? sichtbar(e) : null; setR((o) => (o && b && Math.abs(o.x - b.x) + Math.abs(o.y - b.y) + Math.abs(o.width - b.width) + Math.abs(o.height - b.height) < 1 ? o : b)); };
    setR(null);
    const a = setTimeout(f, 320);
    const b = setInterval(f, 400);
    return () => { clearTimeout(a); clearInterval(b); };
  }, [i]); // eslint-disable-line
  // Vorlesen und danach von selbst weiter
  useEffect(() => {
    if (!loud) return hush;
    let off = false;
    const a = setTimeout(() => void tell(spoken(`${t(h.h)}. ${t(h.x)}${h.tu ? ` ${t(h.tu)}` : ''}`), getLang()).then((ok) => { if (ok && !off) setTimeout(() => { if (!off) next.current(i + 1); }, h.tu ? 3500 : 1200); }), 700);
    return () => { off = true; clearTimeout(a); hush(); };
  }, [i, loud]); // eslint-disable-line
  const groups = [...new Set(HALTE.map((x) => x.g))];
  const mine = HALTE.filter((x) => x.g === h.g);
  // Die Karte weicht aus, wenn sie auf dem gezeigten Bereich läge und links daneben Platz ist
  useEffect(() => { if (r) setSide(r.left > innerWidth - 420 && r.width < innerWidth * 0.5 ? 'l' : 'r'); else setSide('r'); }, [r]);
  const last = i === HALTE.length - 1;
  return <>
    {r && <div className="zeigring" aria-hidden style={{ left: Math.max(3, r.left - 5), top: Math.max(3, r.top - 5), width: Math.min(innerWidth - 6, r.width + 10), height: Math.min(innerHeight - 6 - Math.max(0, r.top - 5), r.height + 10) }} />}
    <aside className="rundgang" data-seite={side} aria-label={t('Rundgang')} onMouseDown={(e) => e.stopPropagation()} onKeyDown={(e) => { if (e.key === 'ArrowRight') go(i + 1); else if (e.key === 'ArrowLeft') go(i - 1); else return; e.preventDefault(); }}>
      <header><span className="klein">{t(h.g)}</span><span className="klein leise zahl">{t('{0} von {1}', i + 1, HALTE.length)}</span><span className="fuell" />{voice && <IB title={loud ? t('Vorlesen ausschalten') : t('Vorlesen und von selbst weiter')} on={loud} onClick={() => void setPrefs({ rundgangTon: !loud })}>{loud ? <Volume2 size={17} /> : <VolumeX size={17} />}</IB>}<IB title={t('Alle Halte zeigen')} on={all} onClick={() => setAll(!all)}><ListTree size={17} /></IB><IB title={t('Rundgang beenden')} onClick={() => end()}><X size={17} /></IB></header>
      <span className="balken" aria-hidden><i style={{ width: `${((i + 1) / HALTE.length) * 100}%` }} /></span>
      {all ? <nav className="halte">{groups.map((g) => <section key={g}><h4>{t(g)}</h4>{HALTE.map((x, k) => x.g === g && <button key={k} aria-current={k === i} onClick={() => { setAll(false); go(k); }}>{t(x.h)}</button>)}</section>)}<button onClick={() => void (async () => { end(); await setPrefs({ beispiel: null, rundgang: 0 }); await openTour(); })()}>{t('Neu beginnen, mit frischem Beispielbuch')}</button></nav>
        : <div aria-live="polite"><h2>{t(h.h)}</h2><p>{t(h.x)}</p>{h.tu && <p className="tu"><b>{t('Probier es:')}</b> {t(h.tu)}</p>}</div>}
      <footer><button className="btn" disabled={!i} onClick={() => go(i - 1)}><ArrowLeft size={15} />{t('Zurück')}</button><span className="punkte" aria-hidden>{mine.map((x) => <i key={x.h} data-an={x === h || undefined} />)}</span>{last ? <button className="btn haupt" onClick={() => { end(true); set({ modal: { name: 'neu' } }); }}><PartyPopper size={16} />{t('Eigenes Buch anlegen')}</button> : <button key={i} className="btn haupt" onClick={() => go(i + 1)}>{t('Weiter')}<ArrowRight size={15} /></button>}</footer>
    </aside></>;
}
