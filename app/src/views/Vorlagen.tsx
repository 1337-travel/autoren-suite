import type { ReactNode } from 'react';
import { newId } from '../editor/suggest';
import { t } from '../i18n';
import { api } from '../api';
import { create, get, put, reloadScenes, run } from '../store';

/** Leere Seite mit fertigen Anfängen statt nur einem Satz. */
export function Muster({ h, p, l, foot, top }: { top?: ReactNode; h: string; p: string; l: { id: string; name: string; text: string; run: () => void }[]; foot?: ReactNode }) {
  return <div className="ansicht muster">{top}<h2>{h}</h2><p className="leise">{p}</p><div className="musterkarten">{l.map((x) => <button key={x.id} onClick={x.run}><b>{x.name}</b><span>{x.text}</span></button>)}</div>{foot && <div className="zeile" style={{ flexWrap: 'wrap' }}>{foot}</div>}</div>;
}
/** Sätze von Handlungssträngen, mit denen man anfangen kann. */
export const STRAENGE: { id: string; name: string; text: string; l: string[] }[] = [
  { id: 'haupt', name: 'Außen und innen', text: 'Was geschieht, und was verändert sich in der Hauptfigur?', l: ['Äußere Handlung', 'Innere Entwicklung'] },
  { id: 'neben', name: 'Haupthandlung und Nebenhandlung', text: 'Der klassische Roman mit einer zweiten Geschichte, die die erste spiegelt.', l: ['Haupthandlung', 'Nebenhandlung', 'Beziehung'] },
  { id: 'krimi', name: 'Krimi', text: 'Ermittlung, was wirklich geschah und das Leben der Ermittelnden.', l: ['Ermittlung', 'Was wirklich geschah', 'Privates', 'Falsche Spuren'] },
  { id: 'zeiten', name: 'Zwei Zeiten', text: 'Heute und damals wechseln sich ab, bis sie sich treffen.', l: ['Heute', 'Damals'] },
  { id: 'liebe', name: 'Liebesgeschichte', text: 'Beide Seiten und das, was sie trennt.', l: ['Sie', 'Er', 'Was sie trennt'] },
  { id: 'sicht', name: 'Je Figur ein Strang', text: 'Nimmt die Figuren aus deinem Codex.', l: [] },
];
const FARBEN = ['#2b3fa8', '#b3212f', '#1b6e47', '#a87500', '#7b4bc4', '#c2378a', '#0f7f8c', '#6b5b4b'];
export async function strands(id: string) {
  const s = STRAENGE.find((x) => x.id === id)!;
  const l = s.l.length ? s.l.map((x) => t(x)) : Object.values(get().codex).filter((e) => (e.kind ?? 'figur') === 'figur').slice(0, 8).map((e) => String(e.name));
  for (const [i, name] of (l.length ? l : [t('Neuer Strang')]).entries()) await put('plot', newId(), { kind: 'strang', name, color: FARBEN[i % FARBEN.length], order: i });
}
/** Vorlagen für Notizen in der Recherche: Überschriften und Fragen, die man nur noch beantwortet. */
export const NOTIZEN: { id: string; name: string; text: string; b: [string, string][] }[] = [
  { id: 'ort', name: 'Ein Ort', text: 'Straßen, Licht, Geräusche, Gerüche, Preise.', b: [['Lage', 'Wo genau, wie kommt man hin, was liegt daneben?'], ['Was man sieht', 'Farben, Häuser, Menschen, Licht zu welcher Tageszeit?'], ['Was man hört und riecht', ''], ['Alltag', 'Was kostet ein Kaffee, wann schließen die Läden, wie spricht man dort?'], ['Für das Buch', 'Welche Szenen spielen hier?']] },
  { id: 'zeit', name: 'Eine Zeit', text: 'Alltag, Kleidung, Technik und Geld in einem Jahr.', b: [['Jahr und Ort', ''], ['Was gerade geschah', 'Politik, Wetter, Gesprächsthemen'], ['Alltag', 'Essen, Kleidung, Arbeit, Reisen, Geld'], ['Was es noch nicht gab', ''], ['Wörter der Zeit', ''], ['Quellen', '']] },
  { id: 'beruf', name: 'Ein Beruf', text: 'Tagesablauf, Werkzeug, Fachwörter, typische Fehler.', b: [['Ein gewöhnlicher Tag', ''], ['Werkzeug und Arbeitsplatz', ''], ['Fachwörter und Redensarten', ''], ['Was schiefgehen kann', ''], ['Was Außenstehende falsch verstehen', '']] },
  { id: 'gespraech', name: 'Ein Gespräch', text: 'Fragen und Antworten aus einem Interview.', b: [['Mit wem, wann, wo', 'Darf der Name im Buch stehen?'], ['Meine Fragen', ''], ['Antworten', ''], ['Sätze zum Zitieren', 'Wörtlich, mit Erlaubnis'], ['Noch einmal nachfragen', '']] },
  { id: 'pruefen', name: 'Fakten prüfen', text: 'Behauptung, Fundstelle, stimmt oder nicht.', b: [['Was ich im Buch behaupte', ''], ['Wo es steht', 'Buch, Seite, Internetadresse, Datum'], ['Zweite Quelle', ''], ['Ergebnis', 'Stimmt, stimmt nicht, absichtlich anders']] },
  { id: 'fragen', name: 'Offene Fragen', text: 'Alles, was du noch herausfinden musst.', b: [['Muss ich wissen, bevor ich weiterschreibe', ''], ['Kann bis zur Überarbeitung warten', ''], ['Wen ich fragen kann', '']] },
];
export async function note(id: string, folder: string) {
  const v = NOTIZEN.find((x) => x.id === id)!;
  const i = await create('note', folder, t(v.name));
  if (!i) return;
  const tx = (s: string) => (s ? [{ type: 'text', text: s }] : undefined);
  await run(() => api('scene.set', { id: i, doc: { type: 'doc', content: v.b.flatMap(([h, q]) => [{ type: 'heading', attrs: { level: 2 }, content: tx(t(h)) }, { type: 'paragraph', content: q ? [{ type: 'text', text: t(q), marks: [{ type: 'em' }] }] : undefined }, ...(q ? [{ type: 'paragraph' }] : [])]) } }));
  reloadScenes([i]);
}
