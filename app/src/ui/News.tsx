import { useEffect } from 'react';
import { BookOpen, CalendarRange, Coins, Compass, Eye, GitCompareArrows, Headphones, Image, LibraryBig, ListChecks, Map, Mountain, Palette as PaletteI, Scale, SlidersHorizontal, SpellCheck2, Spline, TabletSmartphone, Timer, Type, UserRound, Waypoints } from 'lucide-react';
import { t } from '../i18n';
import { get, set, setPrefs, useStore } from '../store';
import { openDesk } from '../papier';
import { openTour } from '../tour';
import { closeModal, Modal } from './kit';

/** Was sich mit einer Hauptversion geändert hat. Erscheint einmal, wer neu ist, sieht es nicht. */
const NEWS: [any, string, string, () => void, boolean?][] = [
  [Mountain, 'Landkarten bauen', 'Fertige Karten auf Pergament und über 160 Bausteine: Berge, Städte, Schiffe, Drachen. Mit einem Klick steht die Karte vorn im Buch.', () => set({ view: 'tafel' }), true],
  [UserRound, 'Über 500 Bilder', 'Für Figuren, Wesen, Orte und Gegenstände. Haut, Haare und Hintergrund änderst du selbst.', () => set({ view: 'codex' }), true],
  [Spline, 'Plot neu gebaut', 'Jede Geschichte eine Zeile, jede Szene eine Spalte. Planen und Auswerten sind jetzt getrennt.', () => set({ view: 'plot' }), true],
  [CalendarRange, 'Zeitleiste neu gebaut', 'Ein echter Zeitstrahl mit Ereignissen, Rückblenden und Lücken. Karten ziehst du auf einen anderen Tag.', () => set({ view: 'zeit' }), true],
  [SpellCheck2, 'Stilprüfung mit eigenem Platz', 'Jeder Hinweis im ganzen Satz, mit Erklärung, daneben dein Text.', () => set({ view: 'stil' }), true],
  [Map, 'Rundgang mit fertigem Beispielbuch', '59 Halte durch das ganze Programm. Im Beispielbuch ist alles ausgefüllt, und auf Wunsch liest eine Stimme vor.', () => void openTour()],
  [BookOpen, 'Echte Buchseiten', 'Unten und am Rand steht, wie viele Seiten dein Buch gedruckt hat. Das Programm setzt es dafür wirklich.', () => set({ modal: { name: 'umfang' } }), true],
  [ListChecks, 'Ein Plan für das ganze Buch', 'Was fertig ist, was fehlt und was als Nächstes kommt. Das Programm schaut selbst nach.', () => set({ view: 'plan' }), true],
  [Image, 'Umschlag in fünf Minuten', '36 Entwürfe mit deinem Titel, alles frei verschiebbar, dazu die Ansicht klein im Shop.', () => set({ view: 'ausgabe', seite: 'umschlag' }), true],
  [Coins, 'Klappentext, Preis und Gewinn', 'Fünf Fragen bis zum ersten Entwurf, und was dir von jedem Buch bleibt.', () => set({ view: 'ausgabe', seite: 'klappentext' }), true],
  [GitCompareArrows, 'Widersprüche finden', 'Zwei Augenfarben, falsches Alter, jemand an zwei Orten zugleich: mit den Sätzen dazu.', () => set({ view: 'widerspruch' }), true],
  [Eye, 'Alles neben dem Text', 'Wer in der Szene ist, Notizen mit Aufgaben, offene Stellen und dein Material.', () => set({ view: 'schreiben', inspector: 'blick' }), true],
  [Timer, 'Schreibsprint', 'Zeit und Ziel setzen, losschreiben, danach Ergebnis und Verlauf.', () => set({ modal: { name: 'sprint' } }), true],
  [Scale, 'Dein Buch neben anderen', 'Sätze, Dialog, Stimmung und Kapitel im Vergleich mit Büchern, die deinem ähnlich sind. Dazu Beispiele, Ziele und acht Übungen.', () => set({ view: 'vergleich' }), true],
  [LibraryBig, 'Freie Bücher und eigene E-Books', 'Hol dir Bücher zum Vergleichen ins Regal. Eigene E-Books ohne Kopierschutz bleiben auf deinem Rechner.', () => set({ modal: { name: 'buecherladen' } })],
  [Type, 'Über 1.100 Schriften zum Holen', 'Ansehen mit einem Satz aus deinem Buch, holen, benutzen. Alle sind frei für Bücher, die du verkaufst.', () => set({ modal: { name: 'schriftladen' } })],
  [SlidersHorizontal, 'Aufgeräumte Einstellungen', 'Neu geordnet, mit eigenen Stimmungen, Bedienhilfen, Tippgeräusch, Erinnerungen und Umzug auf einen anderen Rechner.', () => set({ modal: { name: 'einstellungen', data: { tab: 'aussehen' } } })],
  [PaletteI, 'Echtes Papier', 'Neun Papiere, Holz oder Filz darunter, Tinte, Lampenlicht und 21 Schriften. Oder eine fertige Stimmung mit einem Klick.', openDesk, true],
  [Compass, 'Vier Schritte statt vieler Reiter', 'Oben gehst du von Planen über Schreiben und Überarbeiten zum Veröffentlichen. Links stehen die Werkzeuge dazu.', () => set({ view: 'karten' }), true],
  [Waypoints, 'Trägt die Handlung?', 'Fünf Fragen an jede Szene, Spannungskurve, Tempo und was dabei auffällt.', () => set({ view: 'handlung' }), true],
  [Headphones, 'Geführt überarbeiten', 'Stelle für Stelle durch Stil und Fehler, danach hören und andere lesen lassen.', () => set({ view: 'stilgang' }), true],
  [TabletSmartphone, 'Das Buch auf dem Gerät sehen', 'Dein E-Book auf Kindle, tolino, Handy und Tablet, und 22 Gestaltungen für das gedruckte Buch mit deinem eigenen Text.', () => set({ view: 'ausgabe', seite: 'ebook' }), true],
];
export const VERSION = 3.4;
export function News() {
  const open = useStore((s) => !!s.path);
  useEffect(() => { if (get().prefs.neues !== VERSION) void setPrefs({ neues: VERSION }); }, []);
  return <Modal wide title={t('Neu in Version 3')} foot={<button className="btn haupt" onClick={closeModal}>{t('Los geht’s')}</button>}><div className="neues">{NEWS.map(([I, h, p, go, need]) => <button key={h} disabled={need && !open} title={need && !open ? t('Öffne dafür ein Buch.') : undefined} onClick={() => { closeModal(); go(); }}><I size={20} aria-hidden /><b>{t(h)}</b><span className="leise">{t(p)}</span></button>)}</div></Modal>;
}
