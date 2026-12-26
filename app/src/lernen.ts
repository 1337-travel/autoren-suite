import { api } from './api';
import { get, project, put, set, useStore } from './store';
import { komma, num, t } from './i18n';

/** Steckbriefe, Bänder und Sätze dazu. Gerechnet wird in `crates/style/src/profil.rs`. */
export type Profil = { z: Record<string, number>; rede: number[]; satz: number[]; stimmung: number[]; tempo: number[]; wenden: number[]; bogen: number[][]; kapitel: number[]; saetze: number[]; anfaenge: number[]; enden: number[] };
export type Buch = { id?: string; titel: string; autor: string; jahr?: number | null; sprache: string; genre?: string; art: 'frei' | 'eigen' | 'mein' | 'vorbild'; quelle?: string; von?: string; url?: string; ts: number; aus?: number; profil: Profil };
const NONE = {};
export const useShelf = () => useStore((s) => s.regal ?? NONE) as Record<string, Buch>;
export async function loadShelf() { const l = await api('buecher.liste'); set({ regal: l }); return l as Record<string, Buch>; }
/** Im offenen Projekt merken, womit verglichen wird. Ohne Auswahl zählt das ganze Regal. */
export async function onShelf(id: string, on = true) {
  if (!get().path) return;
  const all = Object.keys(get().regal ?? {});
  const l: string[] | undefined = get().settings.vergleich?.regal;
  if (!l && on) return;
  await put('settings', 'vergleich', { regal: on ? [...new Set([...(l ?? []), id])] : (l ?? all).filter((x) => x !== id) });
}
/** Mitgelieferte Steckbriefe freier Romane, ohne Text. */
let refs: Promise<Buch[]> | null = null;
export const references = () => (refs ??= api('buecher.vorbilder').then((l: any[]) => l.map((x) => ({ ...x, id: `v:${x.id}`, art: 'vorbild' as const, ts: 0 }))));

export type M = { k: string; n: string; e: '' | '%' | 'w' | 'x'; u?: string; /** In alten Büchern war es umgekehrt: Diese Richtung ist heute normal */ heute?: 'mehr' | 'weniger'; g: string; was: string; mehr: string; weniger: string; tipp: string; fuer?: string[]; nicht?: string[]; stellen?: boolean };
/** Alle Kennzahlen. `e`: Einheit (Prozent, Wörter, je 1.000 Wörter). `mehr`/`weniger`: was es heißt, darüber oder darunter zu liegen. */
export const METRICS: M[] = [
  { k: 'kapitel_laenge', n: 'Länge der Kapitel', e: 'w', heute: 'weniger', g: 'Aufbau', was: 'Das mittlere Kapitel. Die Hälfte ist länger, die Hälfte kürzer.', mehr: 'Deine Kapitel sind länger. Das gibt Ruhe und Tiefe, macht es aber leichter, das Buch wegzulegen.', weniger: 'Deine Kapitel sind kürzer. Das zieht voran, lässt Szenen aber weniger Raum.', tipp: 'Such in langen Kapiteln die Stelle, an der sich etwas ändert. Dort lässt sich oft gut teilen.' },
  { k: 'szene_laenge', n: 'Länge der Szenen', e: 'w', heute: 'weniger', g: 'Aufbau', was: 'Die mittlere Szene, getrennt durch Leerzeile oder Sternchen.', mehr: 'Deine Szenen laufen länger, ohne Schnitt.', weniger: 'Du schneidest öfter. Das wirkt filmisch und schnell.', tipp: 'Fang eine Szene so spät wie möglich an und hör so früh wie möglich auf.', nicht: ['sachbuch', 'wissenschaft'] },
  { k: 'absatz', n: 'Länge der Absätze', e: 'w', heute: 'weniger', g: 'Aufbau', was: 'Wörter je Absatz.', mehr: 'Deine Absätze sind länger, die Seite wirkt dichter.', weniger: 'Du machst mehr Absätze, die Seite wirkt luftig und schnell.', tipp: 'Ein neuer Gedanke, ein neuer Blick, eine neue Person: Das ist ein neuer Absatz.', stellen: true },
  { k: 'satz', n: 'Länge der Sätze', e: 'w', heute: 'weniger', g: 'Sätze', was: 'Wörter je Satz im Durchschnitt.', mehr: 'Deine Sätze sind länger.', weniger: 'Deine Sätze sind kürzer.', tipp: 'Lies laut. Wo dir die Luft ausgeht, steckt meist ein zweiter Satz.', stellen: true },
  { k: 'satz_kurz', n: 'Sehr kurze Sätze', e: '%', heute: 'mehr', g: 'Sätze', was: 'Anteil der Sätze mit höchstens fünf Wörtern.', mehr: 'Du arbeitest viel mit kurzen Sätzen. Das treibt an, kann aber abgehackt klingen.', weniger: 'Kurze Sätze sind bei dir selten. Einer an der richtigen Stelle sitzt.', tipp: 'Ein kurzer Satz wirkt am stärksten nach zwei langen.', stellen: true },
  { k: 'satz_lang', n: 'Sehr lange Sätze', e: '%', heute: 'weniger', g: 'Sätze', was: 'Anteil der Sätze mit 30 Wörtern oder mehr.', mehr: 'Du baust viele lange Sätze.', weniger: 'Lange Sätze sind bei dir selten.', tipp: 'Lange Sätze tragen Stimmung und Gedanken, bremsen aber jede Action.', stellen: true },
  { k: 'rhythmus', n: 'Abwechslung im Satzbau', e: '', u: 'Punkte', g: 'Sätze', was: 'Wie verschieden lang zwei Sätze hintereinander sind, im Verhältnis zu deiner mittleren Satzlänge. 0 heißt: alle gleich lang.', mehr: 'Kurze und lange Sätze wechseln sich bei dir stärker ab.', weniger: 'Deine Sätze sind einander ähnlicher. Das kann eintönig klingen.', tipp: 'Lies einen Absatz laut und klopf bei jedem Satzende. Klopfst du im Takt, fehlt Abwechslung.', stellen: true },
  { k: 'frage', n: 'Fragen', e: '%', u: 'der Sätze', g: 'Sätze', was: 'Anteil der Sätze mit Fragezeichen.', mehr: 'Bei dir wird mehr gefragt. Fragen halten Leser wach.', weniger: 'Bei dir wird weniger gefragt.', tipp: 'Eine offene Frage am Ende eines Abschnitts zieht weiter.', stellen: true },
  { k: 'ausruf', n: 'Ausrufezeichen', e: '%', u: 'der Sätze', heute: 'weniger', g: 'Sätze', was: 'Anteil der Sätze mit Ausrufezeichen.', mehr: 'Du setzt mehr Ausrufezeichen. Zu viele wirken laut.', weniger: 'Du setzt wenige Ausrufezeichen.', tipp: 'Streich ein Ausrufezeichen und lies den Satz noch einmal. Meist trägt er auch so.' },
  { k: 'rede', n: 'Dialog', e: '%', u: 'des Textes', g: 'Figuren', was: 'So viele Wörter stehen in wörtlicher Rede.', mehr: 'Bei dir wird mehr gesprochen. Das macht schnell und lebendig.', weniger: 'Bei dir wird mehr erzählt als gesprochen.', tipp: 'Steht irgendwo „sie stritten sich“? Lass sie streiten.', nicht: ['sachbuch', 'wissenschaft', 'lyrik'], stellen: true },
  { k: 'sagte', n: 'Schlichte Redebegleitung', e: '%', u: 'der Verben beim Reden', heute: 'mehr', g: 'Figuren', was: 'Wie oft „sagte“, „fragte“ und „antwortete“ stehen statt auffälliger Wörter wie „knurrte“ oder „hauchte“.', mehr: 'Du bleibst öfter bei „sagte“. Das liest man fast unsichtbar.', weniger: 'Du benutzt mehr auffällige Redewörter. Sie lenken vom Gesagten ab, wenn es viele sind.', tipp: 'Zeig in der Rede selbst, wie jemand spricht. Dann reicht „sagte“.', nicht: ['sachbuch', 'wissenschaft', 'lyrik'] },
  { k: 'ich', n: 'Ich-Erzählung', e: '%', u: 'der Fürwörter', g: 'Figuren', was: 'Anteil von „ich, mir, mein“ gegenüber „er, sie, ihm, ihr“ außerhalb der Rede.', mehr: 'Dein Text ist näher am Ich.', weniger: 'Dein Text erzählt mehr von außen über andere.', tipp: 'Das ist eine Entscheidung, kein Fehler. Wichtig ist nur, dass sie im ganzen Buch gilt.', nicht: ['wissenschaft'] },
  { k: 'praesens', n: 'Gegenwart', e: '%', u: 'der Verben', g: 'Figuren', was: 'Anteil der Verben in der Gegenwart, außerhalb der Rede.', mehr: 'Du erzählst mehr in der Gegenwart.', weniger: 'Du erzählst mehr in der Vergangenheit.', tipp: 'Liegt der Wert zwischen 20 und 80, wechselst du die Zeit. Prüf, ob das Absicht ist.' },
  { k: 'sinne', n: 'Wörter für die Sinne', e: 'x', g: 'Bilder', was: 'Sehen, Hören, Riechen, Schmecken und Fühlen zusammen.', mehr: 'Dein Text spricht die Sinne stärker an.', weniger: 'Dein Text spricht die Sinne weniger an.', tipp: 'Nimm in jede Szene einen Geruch, ein Geräusch oder etwas zum Anfassen auf.', nicht: ['sachbuch', 'wissenschaft'], stellen: true },
  { k: 'sehen', n: 'Sehen', e: 'x', g: 'Bilder', was: 'Farben, Licht und Blicke.', mehr: 'Man sieht bei dir viel.', weniger: 'Man sieht bei dir wenig.', tipp: 'Ein genaues Detail ist stärker als drei allgemeine.', nicht: ['sachbuch', 'wissenschaft'], stellen: true },
  { k: 'hoeren', n: 'Hören', e: 'x', g: 'Bilder', was: 'Geräusche, Stimmen und Stille.', mehr: 'Man hört bei dir viel.', weniger: 'Man hört bei dir wenig.', tipp: 'Was hört die Figur, wenn sie die Augen schließt?', nicht: ['sachbuch', 'wissenschaft'], stellen: true },
  { k: 'riechen', n: 'Riechen', e: 'x', g: 'Bilder', was: 'Düfte und Gestank. Der seltenste Sinn, und der, an den man sich am längsten erinnert.', mehr: 'Bei dir riecht es öfter nach etwas.', weniger: 'Gerüche fehlen fast.', tipp: 'Ein Geruch beim Betreten eines Raums ersetzt drei Sätze Beschreibung.', nicht: ['sachbuch', 'wissenschaft'], stellen: true },
  { k: 'fuehlen', n: 'Fühlen', e: 'x', g: 'Bilder', was: 'Wärme, Kälte, Schmerz und alles, was die Haut spürt.', mehr: 'Bei dir spürt man viel am eigenen Körper.', weniger: 'Der Körper kommt wenig vor.', tipp: 'Statt „er hatte Angst“: Was macht die Angst mit seinen Händen?', nicht: ['sachbuch', 'wissenschaft'], stellen: true },
  { k: 'adjektive', n: 'Adjektive', e: 'x', heute: 'weniger', g: 'Wörter', was: 'Eigenschaftswörter wie „alt“, „rot“ oder „müde“.', mehr: 'Du beschreibst mehr mit Adjektiven.', weniger: 'Du kommst mit weniger Adjektiven aus.', tipp: 'Viele Adjektive sind kein Fehler. Aber stehen zwei vor einem Wort, reicht oft eins.', stellen: true },
  { k: 'adverbien', n: 'Adverbien', e: 'x', g: 'Wörter', was: 'Wörter wie „plötzlich“, „sehr“ oder „dort“.', mehr: 'Du benutzt mehr Adverbien.', weniger: 'Du benutzt weniger Adverbien.', tipp: 'Ein starkes Verb ersetzt oft Verb und Adverb: „er ging schnell“ wird „er eilte“.', stellen: true },
  { k: 'verben', n: 'Verben', e: 'x', g: 'Wörter', was: 'Tätigkeiten. Sie bewegen den Text.', mehr: 'Du benutzt mehr Verben. Das bewegt den Text.', weniger: 'Du benutzt weniger Verben. Es wird mehr benannt als getan.', tipp: 'Such Sätze mit „war“ und „hatte“. Oft steckt ein besseres Verb darin.', stellen: true },
  { k: 'nominal', n: 'Steife Hauptwörter', e: 'x', heute: 'weniger', g: 'Wörter', was: 'Wörter auf -ung, -heit und -keit, die ein Verb verstecken.', mehr: 'Dein Text klingt amtlicher.', weniger: 'Dein Text klingt lebendiger.', tipp: 'Aus „die Durchführung der Prüfung“ wird „sie prüfte“.', fuer: ['sachbuch', 'wissenschaft'] },
  { k: 'passiv', n: 'Passiv', e: 'x', g: 'Wörter', was: 'Sätze, in denen nicht steht, wer etwas tut.', mehr: 'Du schreibst öfter im Passiv.', weniger: 'Du schreibst selten im Passiv.', tipp: 'Passiv ist richtig, wenn der Täter unbekannt ist. Sonst nenn ihn.' },
  { k: 'filter', n: 'Umweg über sah, hörte, wusste', e: 'x', g: 'Wörter', was: '„Sie sah“, „er hörte“, „ich spürte“: Wörter, die sich zwischen Leser und Erlebnis schieben.', mehr: 'Du berichtest öfter, dass jemand etwas wahrnimmt.', weniger: 'Du lässt Leser direkt erleben.', tipp: 'Aus „Sie hörte, wie die Tür knallte“ wird „Die Tür knallte“.', nicht: ['sachbuch', 'wissenschaft'] },
  { k: 'fuell', n: 'Füllwörter', e: 'x', g: 'Wörter', was: '„Eigentlich“, „irgendwie“, „halt“, außerhalb der Rede.', mehr: 'Du benutzt mehr Füllwörter.', weniger: 'Du kommst mit wenigen Füllwörtern aus.', tipp: 'Unter „Sätze“ gehst du sie der Reihe nach durch.' },
  { k: 'wortschatz', n: 'Wortschatz', e: '%', u: 'verschieden', g: 'Wörter', was: 'So viele verschiedene Wörter stehen im Schnitt auf 500 Wörtern.', mehr: 'Du wechselst deine Wörter stärker ab.', weniger: 'Du wiederholst Wörter öfter. Bei Kinderbüchern ist das gewollt.', tipp: 'Unter „Alle Berichte, Häufige Wörter“ siehst du deine Lieblingswörter.' },
  { k: 'wortlaenge', n: 'Länge der Wörter', e: '', u: 'Buchstaben', g: 'Wörter', was: 'Buchstaben je Wort.', mehr: 'Deine Wörter sind länger, der Text liest sich schwerer.', weniger: 'Deine Wörter sind kürzer, der Text liest sich leichter.', tipp: 'Lange Wörter lassen sich oft teilen oder durch kurze ersetzen.', fuer: ['kinderbuch', 'sachbuch', 'wissenschaft'] },
  { k: 'lesbar', n: 'Lesbarkeit', e: '', u: 'von 100', g: 'Wörter', was: 'Nach Flesch: 80 ist sehr leicht, 50 mittel, 30 schwer. Sagt etwas über Verständlichkeit, nichts über Qualität.', mehr: 'Dein Text ist leichter zu lesen.', weniger: 'Dein Text ist schwerer zu lesen.', tipp: 'Kürzere Sätze und kürzere Wörter helfen beide.', fuer: ['kinderbuch', 'sachbuch', 'wissenschaft'] },
];
export const metricsFor = (type = project().archetype ?? 'roman') => METRICS.filter((m) => (!m.fuer || m.fuer.includes(type)) && !m.nicht?.includes(type));
export const metric = (k: string) => METRICS.find((m) => m.k === k)!;
export const GROUPS = ['Aufbau', 'Sätze', 'Figuren', 'Bilder', 'Wörter'];
export function show(m: M, v: number | undefined): string {
  if (v === undefined || Number.isNaN(v)) return '–';
  const s = Math.abs(v) >= 100 ? num(Math.round(v)) : v.toFixed(Math.abs(v) >= 10 || Number.isInteger(v) ? 0 : Math.abs(v) < 0.95 ? 2 : 1).replace('.', komma());
  return m.e === '%' ? `${s} %` : s;
}
export const unit = (m: M) => (m.u ? t(m.u) : m.e === 'w' ? t('Wörter') : m.e === 'x' ? t('je 1.000 Wörter') : m.e === '%' && m.k.startsWith('satz') ? t('der Sätze') : '');
/** Quantil einer unsortierten Liste. */
export function quant(v: number[], p: number): number {
  const s = [...v].sort((a, b) => a - b);
  const i = (s.length - 1) * p;
  const f = Math.floor(i);
  return s[f] + (s[Math.min(f + 1, s.length - 1)] - s[f]) * (i - f);
}
export type Band = { v: number[]; lo: number; q1: number; mid: number; q3: number; hi: number };
/** Ab zehn Büchern der Bereich von acht aus zehn. Darunter wäre das erfunden: Dann reicht er vom kleinsten bis zum größten Wert. */
export const VIELE = 10;
export function band(books: Buch[], k: string): Band | null {
  const v = books.map((b) => b.profil.z[k]).filter((x) => x !== undefined);
  if (!v.length) return null;
  const all = v.length < VIELE;
  return { v, lo: all ? Math.min(...v) : quant(v, 0.1), q1: quant(v, 0.25), mid: quant(v, 0.5), q3: quant(v, 0.75), hi: all ? Math.max(...v) : quant(v, 0.9) };
}
/** Wie weit neben dem Band? 0 = darin, sonst in Bandbreiten nach oben oder unten. Unter fünf Büchern sagt das nichts. */
export function away(b: Band | null, x: number | undefined, least = 0.4): number {
  if (!b || x === undefined || b.v.length < 5) return 0;
  const w = Math.max(b.hi - b.lo, Math.abs(b.mid) * 0.12, least);
  return x > b.hi ? (x - b.hi) / w : x < b.lo ? (x - b.lo) / w : 0;
}
/** So viele Wörter braucht das eigene Buch, damit die Zahlen kein Zufall sind. */
export const GENUG = 5000;
export const GENUG_VERLAUF = 10000;
/** „Höher als bei 9 von 10 Büchern“ */
export function rank(b: Band, x: number): string {
  const n = b.v.length;
  const under = b.v.filter((y) => y < x).length;
  if (n < 3) return x > b.mid ? t('mehr als im Vergleich') : x < b.mid ? t('weniger als im Vergleich') : t('genau wie im Vergleich');
  if (under >= n / 2) return under === n ? t('höher als bei allen {0} Büchern', n) : t('höher als bei {0} von {1} Büchern', under, n);
  const over = b.v.filter((y) => y > x).length;
  return over === n ? t('niedriger als bei allen {0} Büchern', n) : t('niedriger als bei {0} von {1} Büchern', over, n);
}
export type Ziel = { lo: number; hi: number; von: string };
export const goals = () => (get().settings.vergleich?.ziele ?? {}) as Record<string, Ziel>;
export const setGoal = (k: string, z: Ziel | null) => { const g = { ...goals() }; if (z) g[k] = z; else delete g[k]; return put('settings', 'vergleich', { ziele: g }); };
export const inGoal = (z: Ziel, x: number | undefined) => x !== undefined && x >= z.lo && x <= z.hi;
/** Womit ein Kapitel anfängt oder aufhört, in der Reihenfolge des Kerns. */
export const EDGE = ['', 'Rede', 'Frage', 'Kurzer Satz', 'Zeit oder Tag', 'Erzählung'];
export const openStudy = (tab?: string, book?: string) => set({ modal: null, view: 'vergleich', vergleichTab: tab, vergleichBuch: book });
