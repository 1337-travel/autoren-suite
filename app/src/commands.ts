import { dt, t } from './i18n';
import { api } from './api';
import { act, closeProject, flushAll, get, newChapter, newScene, put, run, set, setPrefs, toast, undoStructure, type View } from './store';
import { STEPS, VIEWS } from './views';
import { openDesk } from './papier';

/** Alles, was man auslösen kann: für die Suche (Strg+K) und für eigene Tastenkürzel. */
export type Command = { id: string; name: string; also?: string; keys?: string; run: () => void; start?: boolean };
const modal = (name: string, data?: any) => () => set({ modal: { name, data } });
const pub = (seite: string) => () => set({ view: 'ausgabe', seite });
const kind = (k: string, name: string) => () => void run(async () => { const id = await put('codex', '', { kind: k, name }); set({ view: 'codex' }); setTimeout(() => dispatchEvent(new CustomEvent('codex', { detail: id })), 60); });
const inspect = (k: string) => () => set({ view: 'schreiben', inspector: k });
/** Kürzel, die fest zum Programm gehören. „also“ sind Wörter, unter denen man es auch sucht. */
export const COMMANDS: Command[] = [
  { id: 'szene', name: 'Neue Szene', keys: 'Strg+Eingabe', run: () => void newScene() },
  { id: 'kapitel', name: 'Neues Kapitel', run: () => void newChapter() },
  { id: 'figur', name: 'Neue Figur', also: 'Person Charakter Codex', run: kind('figur', t('Neue Figur')) },
  { id: 'ort', name: 'Neuer Ort', also: 'Schauplatz Codex', run: kind('ort', t('Neuer Ort')) },
  { id: 'namen', name: 'Namen finden', also: 'Generator Vorname Nachname', run: modal('namen') },
  { id: 'verzeichnis', name: 'Personenverzeichnis oder Glossar', also: 'Dramatis personae Register', run: modal('verzeichnis') },
  { id: 'kalender', name: 'Kalender dieser Welt', also: 'Fantasy Monate Zeitrechnung', run: modal('kalender') },
  { id: 'wiki', name: 'Codex als Webseite speichern', also: 'Wiki HTML Begleitheft', run: () => void import('./wiki').then((m) => m.saveWiki(false)) },
  { id: 'suchen', name: 'Im Buch suchen', also: 'finden', keys: 'Strg+F', run: modal('suche') },
  { id: 'ersetzen', name: 'Suchen und ersetzen', also: 'umbenennen Name ändern', keys: 'Strg+H', run: modal('suche', { replace: true }) },
  { id: 'zen', name: 'Ablenkungsfrei schreiben', also: 'Vollbild Fokus Zen', keys: 'F11', run: () => set({ view: 'schreiben', zen: true }) },
  { id: 'leiste', name: 'Seitenleiste ein- und ausblenden', run: () => set({ inspector: get().inspector ? null : 'karte' }) },
  { id: 'geteilt', name: 'Zweites Feld daneben öffnen', also: 'geteilt Fenster teilen', run: () => { set({ view: 'schreiben' }); void setPrefs({ geteilt: get().prefs.geteilt ? null : 'szene', drittes: null }); } },
  { id: 'schreibmaschine', name: 'Schreibmaschine ein- und ausschalten', also: 'Zeile auf halber Höhe', run: () => void setPrefs({ schreibmaschine: !get().prefs.schreibmaschine }) },
  { id: 'kommentar', name: 'Kommentar an der Markierung', keys: 'Strg+Alt+K', run: () => void import('./views/Write').then((m) => m.addComment()) },
  { id: 'offen', name: 'Offene Stelle merken', also: 'TODO später nachschauen Platzhalter', keys: 'Strg+Alt+O', run: () => void import('./ui/Seite').then((m) => m.markOpen()) },
  { id: 'stellen', name: 'Offene Stellen abarbeiten', also: 'TODO Liste', run: inspect('offen') },
  { id: 'blick', name: 'In dieser Szene', also: 'Figuren Ort Material nachsehen', run: inspect('blick') },
  { id: 'notizen', name: 'Notizen und Aufgaben', also: 'To-do abhaken', run: inspect('notizen') },
  { id: 'sprint', name: 'Schreibsprint', also: 'Timer Pomodoro Wecker Sitzung', run: modal('sprint') },
  { id: 'vorlesen', name: 'Ab hier vorlesen', also: 'Stimme hören', run: () => void import('./editor/tts').then((m) => m.speak()) },
  { id: 'still', name: 'Vorlesen beenden', run: () => void import('./editor/tts').then((m) => m.stop()) },
  { id: 'diktat', name: 'Diktieren', also: 'sprechen Mikrofon', run: modal('diktat') },
  { id: 'synonyme', name: 'Synonyme', also: 'Thesaurus anderes Wort', run: inspect('synonyme') },
  { id: 'kommentare', name: 'Kommentare ansehen', run: inspect('kommentare') },
  { id: 'aenderungen', name: 'Vorgeschlagene Änderungen ansehen', also: 'Lektorat Überarbeitung', run: inspect('aenderungen') },
  { id: 'stil', name: 'Stilprüfung', also: 'Füllwörter Wiederholungen Passiv', run: () => set({ view: 'stil' }) },
  { id: 'handy', name: 'Handy verbinden', also: 'Smartphone Telefon Notiz unterwegs WLAN', run: modal('handy') },
  { id: 'einlesen', name: 'Datei einlesen', also: 'Import Word Scrivener Papyrus Markdown', run: modal('einlesen') },
  { id: 'pdf', name: 'Als Buch-PDF ausgeben', also: 'drucken Export', run: pub('druck') },
  { id: 'epub', name: 'Als E-Book ausgeben', also: 'EPUB Kindle Tolino Export', run: pub('ebook') },
  { id: 'word', name: 'Als Word-Datei ausgeben', also: 'docx Normseite Verlag Export', run: pub('word') },
  { id: 'testleser', name: 'Datei für Testleser', also: 'Beta Leser Feedback', run: pub('leser') },
  { id: 'umschlag', name: 'Umschlag gestalten', also: 'Cover Titelbild', run: pub('umschlag') },
  { id: 'klappentext', name: 'Klappentext schreiben', also: 'Beschreibung Werbetext Blurb', run: pub('klappentext') },
  { id: 'preis', name: 'Preis und Gewinn ausrechnen', also: 'Honorar Tantiemen Kosten verdienen', run: pub('preis') },
  { id: 'mp3', name: 'Als Hörbuch ausgeben', also: 'MP3 Audio Stimme', run: pub('hoeren') },
  { id: 'katalog', name: 'Alle Bände ausgeben', also: 'Reihe Export', run: pub('katalog') },
  { id: 'sichern', name: 'Jetzt sichern', also: 'Backup speichern', run: () => void run(async () => { if (await act('backup.now', {})) toast(t('Gesichert und geprüft')); }) },
  { id: 'stand', name: 'Stand der Szene festhalten', also: 'Version Schnappschuss', keys: 'Strg+Umschalt+S', run: () => void run(async () => { const f = get().focus; if (!f) return; await flushAll(); await api('snap.create', { scene: f, name: t('Stand vom {0}', dt(Date.now())) }); toast(t('Stand gespeichert')); }) },
  { id: 'fassungen', name: 'Frühere Fassungen', also: 'zurückholen gelöscht wiederherstellen Backup Version', run: modal('zurueckholen') },
  { id: 'rueck', name: 'Gliederung: rückgängig', keys: 'Strg+Alt+Z', run: () => void undoStructure() },
  { id: 'reihe', name: 'Buchreihe', also: 'Serie Band', run: modal('reihe') },
  { id: 'papier', name: 'Papier und Schrift', also: 'Font Schriftart Bütten Holz Filz Lampe Tinte Stimmung Hintergrund', run: openDesk },
  { id: 'schriftladen', name: 'Schriften holen', also: 'Font herunterladen Google Fonts Schriftart Download Laden', start: true, run: modal('schriftladen') },
  { id: 'buecherladen', name: 'Bücher zum Vergleichen', also: 'E-Book Gutenberg Regal Bibliothek herunterladen Download Laden', start: true, run: modal('buecherladen') },
  { id: 'dunkel', name: 'Hell oder dunkel', also: 'Nacht Dark Mode Farben', start: true, run: () => void setPrefs({ theme: document.documentElement.dataset.theme === 'nacht' ? 'loeschblatt' : 'nacht' }) },
  { id: 'einstellungen', name: 'Einstellungen', also: 'Optionen', start: true, run: modal('einstellungen') },
  { id: 'kuerzel', name: 'Tastenkürzel', also: 'Shortcuts Tasten', keys: 'Strg+Umschalt+7', start: true, run: modal('einstellungen', { tab: 'tasten' }) },
  { id: 'hilfe', name: 'Hilfe', also: 'Handbuch Anleitung', keys: 'F1', start: true, run: modal('hilfe') },
  { id: 'neu', name: 'Was ist neu', also: 'Version Update', start: true, run: modal('neues') },
  { id: 'schliessen', name: 'Alle Bücher', also: 'Projekt schließen Startseite', run: () => void closeProject() },
];
export const viewCommands = (): Command[] => VIEWS.map(([k, l], i) => ({ id: `ansicht:${k}`, name: l, also: STEPS.find((s) => s.show.includes(k))?.name, keys: i < 10 ? `Strg+${(i + 1) % 10}` : undefined, run: () => set({ view: k as View }) }));
/** „Strg+Umschalt+K“ aus einem Tastendruck. */
export function chord(e: KeyboardEvent): string | null {
  const k = e.key;
  if (['Control', 'Shift', 'Alt', 'Meta', 'AltGraph', 'Dead'].includes(k)) return null;
  const n: Record<string, string> = { Enter: 'Eingabe', ' ': 'Leertaste', ArrowUp: 'Hoch', ArrowDown: 'Runter', ArrowLeft: 'Links', ArrowRight: 'Rechts', Delete: 'Entf', Backspace: 'Rück', Escape: 'Esc' };
  const m = [(e.ctrlKey || e.metaKey) && 'Strg', e.altKey && 'Alt', e.shiftKey && 'Umschalt'].filter(Boolean);
  return [...m, n[k] ?? (k.length === 1 ? k.toUpperCase() : k)].join('+');
}
export const keyLabel = (s: string) => s.split('+').map((x) => t(x)).join('+');
export const ownKeys = (): Record<string, string> => get().prefs.kuerzel ?? {};
/** Eigene Kürzel gehen vor. Gibt zurück, ob eins gepasst hat. */
export function runKey(e: KeyboardEvent): boolean {
  const own = ownKeys();
  const c = Object.keys(own).length ? chord(e) : null;
  const id = c && Object.keys(own).find((k) => own[k] === c);
  const x = id && [...COMMANDS, ...viewCommands()].find((y) => y.id === id);
  if (!x || (!get().path && !x.start)) return false;
  x.run();
  return true;
}
/** Wo welche Einstellung steht, damit die Suche direkt dorthin führt. */
export const SETTINGS: [string, string, string?][] = [
  ['Titel', 'buch'], ['Impressum', 'buch'], ['ISBN', 'buch'], ['Sprache des Buchs', 'buch'], ['Etiketten und Status', 'listen'], ['Tagesziel', 'ziele', 'Wörter Frist'],
  ['Farben', 'aussehen', 'Thema dunkel hell'], ['Stimmungen', 'aussehen', 'Papier Licht Unterlage'], ['Schriftgröße', 'aussehen', 'Größe Text'], ['Zeilenabstand', 'aussehen'], ['Zeilenlänge', 'aussehen', 'Breite'], ['Sprache der Oberfläche', 'aussehen', 'Englisch'], ['Sichtbare Ansichten', 'aussehen'],
  ['Durchscheinende Flächen', 'hilfen', 'Glas Transparenz'], ['Größe der Oberfläche', 'hilfen', 'Zoom Lupe'], ['Abstand der Buchstaben', 'hilfen', 'Leseschwäche Legasthenie'], ['Bewegungen abschalten', 'hilfen', 'Animation ruhig'], ['Erklärungen beim Überfahren zeigen', 'hilfen', 'Tipps Hilfe'],
  ['Absätze einrücken', 'schreiben'], ['Schreibmaschine', 'schreiben', 'Zeile Mitte'], ['Tippgeräusch', 'schreiben', 'Ton Klang'], ['Bildschirmpause', 'schreiben', 'Erinnerung'], ['Schreibzeit', 'schreiben', 'Erinnerung Uhrzeit'], ['Anführungszeichen', 'schreiben', 'Guillemets'], ['Ganzes Buch vereinheitlichen', 'schreiben'],
  ['Schriften', 'schriften', 'Schriftart Font holen'], ['Regal', 'bibliothek', 'Vergleich Bücher E-Book'], ['Download-Ordner', 'bibliothek'],
  ['Neue Bücher', 'neu', 'Vorgabe Verlag Anschrift'], ['Ordner für deine Bücher', 'neu', 'Speicherort'], ['Ort der Sicherungen', 'sicherung', 'Backup'], ['Lesbare Kopie als Textdateien', 'sicherung', 'Markdown'], ['Ablage für geholte Schriften und Bücher', 'sicherung', 'Speicherplatz Laufwerk'],
  ['Abgleich zwischen Geräten', 'abgleich', 'Sync Cloud'], ['Leute einladen', 'abgleich', 'Lektorat Co-Autor'], ['Rechtschreibung', 'pruefung', 'Wörterbuch eigene Wörter'], ['Vorlesestimme', 'pruefung', 'Clara'], ['LanguageTool verbinden', 'pruefung', 'Duden'],
  ['Browser-Erweiterung', 'daten'], ['Datenschutz', 'daten', 'Internet Verbindungen Privatsphäre'], ['Updates', 'programm'], ['Einen Kaffee spendieren', 'programm', 'PayPal Spenden Unterstützen'], ['Auf einen anderen Rechner mitnehmen', 'programm', 'Export Import Einstellungen Umzug'], ['Tastenkürzel', 'tasten'],
];
