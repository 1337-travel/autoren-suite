import { getLang, t } from '../i18n';
import { get, project } from '../store';

export const CAT: Record<string, string> = {
  fuellwort: 'Füllwörter', phrase: 'Phrasen', wiederholung: 'Wiederholungen', passiv: 'Passiv', partizip: 'Partizipien', adjektiv: 'Viele Adjektive', adverb: 'Adverbien', filterwort: 'Umweg über sah, hörte, wusste', nominalstil: 'Steife Hauptwörter', gleichzeitigkeit: 'Scheinbar gleichzeitig',
  satzlaenge: 'Lange Sätze', rhythmus: 'Gleichförmiger Rhythmus', dialoganteil: 'Dialoganteil', sprechverb: 'Auffällige Sprechverben', haeufigkeit: 'Häufige Wörter', lesbarkeit: 'Lesbarkeit',
};
/** Schwellen je Genre: ab wann ein Satz als lang gilt und wie weit Wiederholungen auseinanderliegen dürfen. */
export const GENRE: Record<string, { name: string; opts: { long_sentence?: number; window?: number }; long: [number, number] }> = {
  '': { name: 'Ohne Vorgabe', opts: {}, long: [10, 18] },
  spannung: { name: 'Krimi, Thriller', opts: { long_sentence: 24, window: 300 }, long: [8, 14] },
  liebe: { name: 'Liebesroman, Unterhaltung', opts: { long_sentence: 28, window: 260 }, long: [9, 16] },
  fantasy: { name: 'Fantasy, historischer Roman', opts: { long_sentence: 32, window: 250 }, long: [11, 19] },
  literarisch: { name: 'Literarischer Roman', opts: { long_sentence: 42, window: 200 }, long: [10, 24] },
  kinder: { name: 'Kinder- und Jugendbuch', opts: { long_sentence: 18, window: 220 }, long: [6, 12] },
  sachbuch: { name: 'Sachbuch, Ratgeber', opts: { long_sentence: 28, window: 180 }, long: [12, 19] },
  wissenschaft: { name: 'Wissenschaft', opts: { long_sentence: 38, window: 120 }, long: [16, 26] },
};
/** Satzlängen als Verlauf: Zacken heißen Abwechslung, eine flache Linie heißt Gleichtakt. */
export function Rhythm({ l, avg }: { l: number[]; avg: number }) {
  if (l.length < 4) return null;
  const step = Math.max(1, Math.ceil(l.length / 140));
  const v = Array.from({ length: Math.ceil(l.length / step) }, (_, i) => Math.max(...l.slice(i * step, i * step + step)));
  const top = Math.max(30, ...v);
  const y = (n: number) => 44 - (Math.min(n, top) / top) * 42;
  return <div><span className="klein leise">{t('Satzlängen im Verlauf')}</span><svg viewBox={`0 0 ${v.length} 46`} preserveAspectRatio="none" role="img" aria-label={t('Satzlängen von {0} bis {1} Wörtern', Math.min(...l), Math.max(...l))} style={{ width: '100%', height: 52, display: 'block' }}>
    <line x1={0} x2={v.length} y1={y(avg)} y2={y(avg)} stroke="var(--linie)" strokeWidth={1} vectorEffect="non-scaling-stroke" />{v.map((n, i) => <rect key={i} x={i + 0.12} width={0.76} y={y(n)} height={44 - y(n)} fill="var(--tinte)" />)}</svg></div>;
}
export const styleOpts = () => {
  const p = get().prefs.stil ?? {};
  const own = get().settings.stil ?? {};
  const g = GENRE[own.genre ?? ''] ?? GENRE[''];
  return { lang: (project().lang ?? 'de').slice(0, 2), ...g.opts, level: p.level ?? 2, skip_dialogue: p.skip_dialogue !== false, off: p.off ?? [], whitelist: own.whitelist ?? [], blacklist: own.blacklist ?? [], ui: getLang() };
};
export type Finding = { cat: string; block: number; from: number; to: number; sev: number; hint: string; group?: string; word: string; vor?: [number, number, number]; um?: [string, string] };

/** Warum das Programm eine Stelle zeigt, in einem Satz. */
export const WARUM: Record<string, string> = {
  fuellwort: 'Wörter, die meist fehlen dürfen: eigentlich, irgendwie, wohl.', phrase: 'Wendungen, die jeder schon oft gelesen hat.', wiederholung: 'Dasselbe Wort steht kurz davor schon einmal.', passiv: 'Man erfährt nicht, wer handelt. Oft ist die aktive Form lebendiger.', partizip: 'Formen wie „lächelnd“ oder „seufzend“ häufen sich leicht.',
  adjektiv: 'Mehrere Adjektive hintereinander. Meist reicht das stärkste.', adverb: 'Ein treffendes Verb sagt oft mehr als „sehr“ oder „schnell“.', filterwort: '„Sie sah, dass er ging“ rückt den Leser weg. „Er ging“ holt ihn heran.', nominalstil: 'Hauptwörter, in denen ein Verb steckt, machen Sätze schwer.', gleichzeitigkeit: 'Zwei Dinge passieren im Satz zugleich, die nur nacheinander gehen.',
  satzlaenge: 'Sätze, bei denen man am Ende den Anfang vergessen hat.', rhythmus: 'Mehrere Sätze sind fast gleich lang. Das liest sich eintönig.', dialoganteil: 'Fast nur Rede oder gar keine.', sprechverb: 'Verben wie „hauchte“ oder „zischte“ lenken von der Rede ab.', haeufigkeit: 'Wörter, die in diesem Abschnitt auffallend oft stehen.', lesbarkeit: 'Der Abschnitt ist im Ganzen schwer zu lesen.',
};
