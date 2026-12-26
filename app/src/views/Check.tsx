import { useEffect, useMemo, useRef, useState } from 'react';
import { api } from '../api';
import { faults, shown as shownRep } from '../editor/grammar';
import { te } from '../meldungen';
import { komma, num, t } from '../i18n';
import { buchszenen, chapterName, find, flushAll, get, parentOf, project, run, scenes, set, setPrefs, useStore, type BNode, placeOf } from '../store';
import { Sel } from '../ui/kit';
import { CAT, styleOpts } from './StylePanel';
import { useScenes } from './Plot';
import { Script } from './Script';

/** Prüfungen über das ganze Buch. */
export function Check() {
  const [tab, setTab] = useState(project().archetype === 'drehbuch' ? 'drehbuch' : 'uebersicht');
  const film = project().archetype === 'drehbuch';
  const T: [string, string][] = [...(film ? [['drehbuch', 'Drehbuch'] as [string, string]] : []), ['uebersicht', 'Stil im Überblick'], ['haeufig', 'Häufige Wörter'], ['sprache', 'Rechtschreibung und Grammatik'], ['fertig', 'Ist das Buch fertig?']];
  return <><div className="ansicht-kopf"><h2>{t('Alle Berichte')}</h2><nav className="reiter" role="tablist" style={{ height: 34 }}>{T.map(([k, l]) => <button key={k} role="tab" aria-selected={tab === k} onClick={() => setTab(k)}>{t(l)}</button>)}</nav></div>
    <div className="ansicht" key={tab}>{tab === 'drehbuch' ? <Script /> : tab === 'uebersicht' ? <Heat /> : tab === 'haeufig' ? <Freq /> : tab === 'sprache' ? <Lt /> : <Ready />}</div></>;
}
/** Stufen der Lesbarkeit nach Flesch, je Sprache schon passend gerechnet. */
const EASE = ['sehr leicht', 'leicht', 'mittel', 'schwer', 'sehr schwer'];
const ease = (f: number) => (f >= 80 ? 0 : f >= 62 ? 1 : f >= 47 ? 2 : f >= 32 ? 3 : 4);
function Heat() {
  const sc = useScenes();
  const [r, setR] = useState<Record<string, any>>({});
  const [cat, setCat] = useState('');
  const [see, setSee] = useState('lesbar');
  const [per, setPer] = useState('szene');
  useEffect(() => { let off = false; void run(async () => { await flushAll(); const todo = sc.filter((x) => x.n.words); let neu: Record<string, any> = {}; for (const [i, s] of todo.entries()) { if (off) return; neu[s.n.id] = await api('style.analyze', { ids: [s.n.id], opts: styleOpts() }); if (!off && (i % 8 === 7 || i === todo.length - 1)) { const x = neu; neu = {}; setR((o) => ({ ...o, ...x })); } } }); return () => { off = true; }; }, []); // eslint-disable-line
  const all = sc.filter((x) => x.n.words).length;
  const done = Object.keys(r).length;
  const rows = sc.filter((s) => r[s.n.id]).map((s) => { const x = r[s.n.id]; const c: Record<string, number> = {}; x.findings.forEach((f: any) => { c[f.cat] = (c[f.cat] ?? 0) + 1; }); const w = Math.max(1, x.metrics.words); return { s, m: x.metrics, c, w }; });
  const dens = (x: (typeof rows)[number]) => ((cat ? (x.c[cat] ?? 0) : Object.values(x.c).reduce((a, b) => a + b, 0)) / x.w) * 1000;
  const max = Math.max(1, ...rows.map(dens));
  const W = rows.reduce((a, x) => a + x.w, 0);
  const avg = (f: (m: any) => number) => rows.reduce((a, x) => a + f(x.m) * x.w, 0) / Math.max(1, W);
  const pc = (v: number) => Math.round(v <= 1 ? v * 100 : v);
  type R = (typeof rows)[number];
  const chapters: { id: string; ch: string; l: R[] }[] = [];
  for (const x of rows) { const p = parentOf(x.s.n.id)?.id ?? ''; if (chapters.at(-1)?.id !== p) chapters.push({ id: p, ch: chapterName(x.s.n.id) || x.s.ch, l: [] }); chapters.at(-1)!.l.push(x); }
  // Lange Bücher: eine Zeile je Teil oder je zwanzig Kapitel, sonst wird jede Kachel ein Strich
  const bands: { name: string; l: typeof chapters; w: number }[] = [];
  const many = chapters.length > 16;
  const parted = many && chapters.filter((c) => parentOf(c.id)?.kind === 'part').length > chapters.length / 2;
  chapters.forEach((c, i) => {
    const name = !many ? '' : parted ? parentOf(c.id)?.title ?? '' : `${Math.floor(i / 20) * 20 + 1}–${Math.min(chapters.length, Math.floor(i / 20) * 20 + 20)}`;
    if (!bands.length || bands.at(-1)!.name !== name) bands.push({ name, l: [], w: 0 });
    bands.at(-1)!.l.push(c);
    bands.at(-1)!.w += c.l.reduce((a, x) => a + x.w, 0);
  });
  const merge = (l: R[]): R => {
    const w = l.reduce((a, x) => a + x.w, 0);
    const m = (k: string) => l.reduce((a, x) => a + (x.m[k] ?? 0) * x.w, 0) / w;
    const c: Record<string, number> = {};
    l.forEach((x) => Object.entries(x.c).forEach(([k, n]) => { c[k] = (c[k] ?? 0) + n; }));
    return { s: l[0].s, w, c, m: { ...l[0].m, words: l.reduce((a, x) => a + x.m.words, 0), avg_sentence: m('avg_sentence'), dialogue: m('dialogue'), flesch: m('flesch') } };
  };
  const open = (x: R) => set({ view: 'stil', sel: [x.s.n.id], focus: x.s.n.id });
  const fit = (v: number) => Math.max(0.04, Math.min(1, v));
  const tint = (x: R) => fit(see === 'lesbar' ? (85 - x.m.flesch) / 60 : see === 'satz' ? (x.m.avg_sentence - 5) / 22 : see === 'dialog' ? (x.m.dialogue <= 1 ? x.m.dialogue : x.m.dialogue / 100) : dens(x) / max);
  const say = (x: R) => (see === 'lesbar' ? t(EASE[ease(x.m.flesch)]) : see === 'satz' ? t('{0} Wörter je Satz', x.m.avg_sentence.toFixed(1).replace('.', komma())) : see === 'dialog' ? t('{0} % Dialog', pc(x.m.dialogue)) : t('{0} Hinweise je 1.000 Wörter', dens(x).toFixed(0)));
  // Erst zeigen, wenn alles gezählt ist: Halbe Summen sehen aus wie falsche
  if (done < all) return <div className="stapel" role="status" style={{ maxWidth: 420, gap: 8 }}><p className="leise">{t('Prüfe Szene {0} von {1}', num(done), num(all))}</p><span className="balken" style={{ width: '100%' }}><i style={{ width: `${(done / all) * 100}%` }} /></span></div>;
  if (!all) return <div className="leer-hinweis"><h3>{t('Noch kein Text')}</h3><p className="leise">{t('Sobald du etwas geschrieben hast, siehst du hier Satzlängen, Dialog und Lesbarkeit je Szene.')}</p></div>;
  return (
    <div className="stapel" style={{ gap: 22 }}>
      <p title={`Flesch ${Math.round(avg((m) => m.flesch))}, LIX ${Math.round(avg((m) => m.lix))}`}>{num(W)} {t('Wörter')}. {t('Ein Satz hat im Schnitt {0} Wörter.', avg((m) => m.avg_sentence).toFixed(1).replace('.', komma()))} {t('{0} % des Textes sind Dialog.', pc(avg((m) => m.dialogue)))} {t('Lesbarkeit: {0}.', t(EASE[ease(avg((m) => m.flesch))]))}</p>
      <div className="feld"><div className="zeile" style={{ flexWrap: 'wrap' }}><Sel v={see} on={setSee} aria-label={t('Farbe zeigt')} style={{ width: 'auto' }} o={[['lesbar', t('Farbe: Lesbarkeit')], ['satz', t('Farbe: Satzlänge')], ['dialog', t('Farbe: Dialoganteil')], ['dichte', t('Farbe: Dichte der Hinweise')]]} /><span className="klein leise">{see === 'lesbar' ? t('Je kräftiger die Farbe, desto schwerer zu lesen.') : see === 'satz' ? t('Je kräftiger die Farbe, desto länger die Sätze.') : see === 'dialog' ? t('Je kräftiger die Farbe, desto mehr wörtliche Rede.') : t('Je kräftiger die Farbe, desto mehr Hinweise.')} {t('Jede Kachel ist eine Szene, so breit wie ihr Text.')}</span></div>
        <div className="waerme" role="group" aria-label={t('Das Buch in Farben')} style={bands.length > 1 ? { display: 'grid' } : undefined}>{bands.map((b, bi) => <div key={bi} className={bands.length > 1 ? 'waerme-reihe' : 'waerme-ganz'}>{bands.length > 1 && <span className="klein leise kurz" title={b.name}>{b.name}</span>}<div className="waerme-kacheln" style={bands.length > 1 ? { width: `${Math.max(4, (b.w / Math.max(...bands.map((x) => x.w))) * 100)}%` } : undefined}>{b.l.map((c) => <div key={c.id} className="waerme-kapitel" style={{ flexGrow: Math.max(1, c.l.reduce((a, x) => a + x.w, 0)) }}>{bands.length === 1 && <span className="klein leise kurz">{c.ch}</span>}<div>{c.l.map((x) => { const v = tint(x); return <button key={x.s.n.id} style={{ flexGrow: x.w, background: `color-mix(in srgb, var(--tinte) ${Math.round(8 + v * 84)}%, var(--blatt))` }} title={`${x.s.n.title}: ${say(x)}`} aria-label={`${x.s.n.title}: ${say(x)}`} onClick={() => open(x)} />; })}</div></div>)}</div></div>)}</div></div>
      <div className="zeile"><Sel v={cat} on={setCat} aria-label={t('Prüfung')} style={{ width: 'auto' }} o={[['', t('Alle Hinweise')], ...Object.entries(CAT).map(([k, v]) => [k, t(v)] as [string, string])]} /><Sel v={per} on={setPer} aria-label={t('Zusammenfassen')} style={{ width: 'auto' }} o={[['szene', t('Je Szene')], ['kapitel', t('Je Kapitel')]]} /><span className="leise klein">{t('Der Balken zeigt, wie dicht die Hinweise stehen. Klick öffnet die Szene.')}</span></div>
      <table className="tabelle" style={{ maxWidth: 1040, width: '100%', tableLayout: 'fixed' }}><thead><tr><th style={{ width: '40%' }}>{per === 'kapitel' ? t('Kapitel') : t('Szene')}</th><th style={{ width: '18%' }}>{t('Hinweise')}</th><th className="zahl">{t('Wörter')}</th><th className="zahl">{t('Wörter je Satz')}</th><th className="zahl">{t('Dialog')}</th><th>{t('Lesbarkeit')}</th></tr></thead><tbody>{(per === 'kapitel' ? chapters.map((c) => merge(c.l)) : rows).map((x) => { const d = dens(x); const e = ease(x.m.flesch); return <tr key={x.s.n.id} style={{ cursor: 'pointer' }} onClick={() => open(x)}><td style={{ padding: '5px 8px' }} className="kurz" title={x.s.n.title}>{per === 'kapitel' ? chapterName(x.s.n.id) : `${chapterName(x.s.n.id)} › ${x.s.n.title}`}</td><td><div className="zeile"><span style={{ height: 14, width: `${(d / max) * 78}%`, minWidth: d ? 2 : 0, borderRadius: 2, background: 'var(--tinte)' }} /><span className="zahl klein" title={t('{0} Hinweise je 1.000 Wörter', d.toFixed(0))}>{num(cat ? (x.c[cat] ?? 0) : Object.values(x.c).reduce((a, b) => a + b, 0))}</span></div></td><td className="zahl">{num(x.m.words)}</td><td className="zahl">{x.m.avg_sentence.toFixed(1).replace('.', komma())}</td><td className="zahl">{pc(x.m.dialogue)} %</td><td><span className={`lesbar l${e}`}>{t(EASE[e])}</span></td></tr>; })}</tbody></table>
    </div>
  );
}
type Fq = { word: string; count: number; per10k: number; ratio: number | null; score: number; name?: boolean };
function Freq() {
  const [l, setL] = useState<Fq[] | null>(null);
  const [by, setBy] = useState<'auffaellig' | 'anzahl'>('auffaellig');
  useEffect(() => { void run(async () => { await flushAll(); setL(await api('style.frequencies', { lang: (project().lang ?? 'de').slice(0, 2), top: 300 })); }); }, []);
  if (!l) return <p className="leise">{t('Zähle …')}</p>;
  const names = new Set(Object.values(get().codex).flatMap((e: any) => `${e.name ?? ''} ${e.aliases ?? ''}`.toLowerCase().split(/[\s,]+/)));
  const rest = l.filter((x) => !x.name && !names.has(x.word.toLowerCase()));
  const total = l.length ? Math.round((l[0].count / Math.max(1e-9, l[0].per10k)) * 10000) : 0;
  const short = total < 3000;
  // Ein Wort, das dreimal vorkommt, sagt nichts. Je länger das Buch, desto öfter muss es sein
  const least = Math.max(5, Math.round(total / 8000));
  const odd = short ? [] : rest.filter((x) => x.count >= least && x.score > 15 && (x.ratio ?? 0) >= 3).sort((a, b) => b.score - a.score);
  const show = by === 'auffaellig' ? odd : [...rest].sort((a, b) => b.count - a.count).slice(0, 300);
  const times = (r: number) => (r >= 50 ? '> 50' : num(r >= 10 ? Math.round(r) : Math.round(r * 10) / 10));
  return <div className="stapel">
    <div className="zeile" style={{ flexWrap: 'wrap' }}><Sel v={by} on={(v) => setBy(v as any)} aria-label={t('Sortierung')} style={{ width: 'auto' }} o={[['auffaellig', t('Lieblingswörter: öfter als üblich')], ['anzahl', t('Nach Anzahl')]]} /></div>
    <p className="leise" style={{ maxWidth: '66ch' }}>{by === 'auffaellig' ? t('Verglichen mit Romanen, Zeitungen und Untertiteln. „12×“ heißt: zwölfmal so oft wie dort. Ganz rechts steht, wie oft das Wort bei dir vorkommt. Namen sind weggelassen. Klick sucht alle Stellen.') : t('Wörter, die in deinem Buch besonders oft vorkommen, ohne Allerweltswörter wie „und“ und ohne Namen. Klick sucht alle Stellen.')}</p>
    {by === 'auffaellig' && short ? <p>{t('Dafür ist dein Text noch zu kurz. Ab etwa 3.000 Wörtern sieht man, welche Wörter du zu oft benutzt. Bis dahin hilft die Liste „Nach Anzahl“.')}</p> : !show.length ? <p>{t('Kein Wort sticht heraus.')}</p> : <div style={{ columns: '260px', columnGap: 30 }}>{show.map((x) => <button key={x.word} className="zeile" style={{ width: '100%', border: 0, background: 'none', cursor: 'pointer', padding: '3px 0', borderBottom: '1px solid var(--linie)', breakInside: 'avoid' }} onClick={() => set({ modal: { name: 'suche', data: { q: x.word } } })}><span className="fuell" style={{ textAlign: 'left' }}>{x.word}</span>{x.ratio != null && x.ratio >= 2 && <span className="zahl klein" style={{ color: 'var(--tinte)' }}>{times(x.ratio)}×</span>}<span className="zahl leise" style={{ minWidth: 44, textAlign: 'right' }}>{num(x.count)}</span></button>)}</div>}
  </div>;
}
type M = { scene: string; block: number; from: number; to: number; msg: string; rep: string[]; ctx: [string, string, string]; rule: string };
function Lt() {
  const url = useStore((s) => s.prefs.lt_url);
  const [res, setRes] = useState<M[] | null>(null);
  const [state, setState] = useState('');
  const [only, setOnly] = useState('');
  const [show, setShow] = useState(100);
  const [seen, setSeen] = useState(0);
  const sc = scenes(get().binder).filter((n) => n.words);
  const [pick, setPick] = useState(get().focus && sc.some((n) => n.id === get().focus) ? get().focus! : sc[0]?.id ?? '');
  const lang0 = String(project().lang ?? 'de');
  const en = lang0.startsWith('en');
  // Deutsch und Englisch prüft das Programm selbst, ohne Internet und ohne Server
  const own = en || lang0.startsWith('de');
  const [eng, setEng] = useState(own ? 'eigen' : 'lt');
  const cancel = useRef(false);
  useEffect(() => () => { cancel.current = true; }, []);
  const kinds = useMemo(() => { const word = (res ?? []).filter((m) => m.rule === 'WORT').length; return { word, other: (res ?? []).length - word }; }, [res]);
  const erst = useRef(false);
  if (!url && !own) return <div className="leer"><p>{t('Für diese Sprache gibt es keine eingebaute Grammatikprüfung. Du kannst LanguageTool verbinden, am besten als eigenen Server auf deinem Rechner.')}</p><button className="btn haupt" onClick={() => set({ modal: { name: 'einstellungen', data: { tab: 'pruefung' } } })}>{t('LanguageTool verbinden')}</button></div>;
  if (!sc.length) return <div className="leer-hinweis"><h3>{t('Noch kein Text')}</h3><p className="leise">{t('Sobald du etwas geschrieben hast, prüft dein Rechner hier Rechtschreibung, Grammatik und Kommas.')}</p></div>;
  const go = (ids: string[]) => run(async () => {
    setRes([]);
    setSeen(ids.length);
    setShow(100);
    cancel.current = false;
    try {
      await flushAll();
      const lang = { de: 'de-DE', 'de-AT': 'de-AT', 'de-CH': 'de-CH', en: 'en-GB', 'en-US': 'en-US', 'en-GB': 'en-GB' }[(project().lang ?? 'de') as string] ?? lang0;
      const names = new Set(Object.values(get().codex).flatMap((e: any) => [e.name, ...String(e.aliases ?? '').split(',')].flatMap((x) => String(x).trim().split(/\s+/))));
      for (const [k, id] of ids.entries()) {
        if (cancel.current) break;
        setState(t('Szene {0} von {1}', k + 1, ids.length));
        const d = await api('scene.node', { id });
        const bl: string[] = [];
        const w = (n: any) => { if (['paragraph', 'heading', 'verse', 'message', 'screenplay', 'code_block'].includes(n.type)) bl.push((n.content ?? []).map((c: any) => (c.type === 'text' ? c.text : c.type === 'hard_break' ? '\n' : '')).join('')); else (n.content ?? []).forEach(w); };
        w(d);
        if (!bl.some((x) => x.trim())) continue;
        const ctx = (b: number, f: number, to: number): [string, string, string] => [`${f > 45 ? '…' : ''}${bl[b].slice(Math.max(0, f - 45), f)}`, bl[b].slice(f, to), `${bl[b].slice(to, to + 45)}${to + 45 < bl[b].length ? '…' : ''}`];
        let m: M[];
        if (eng === 'eigen') {
          const [g, sp] = await Promise.all([faults(bl), get().prefs.woerterbuch && get().prefs.spell !== false ? api<{ hits?: [number, number][][] }>('spell.check', { lang: lang0, blocks: bl }) : { hits: [] }]);
          m = bl.flatMap((_x, b) => [...(g[b] ?? []).map(([from, to, msg, rep, rule]): M => ({ scene: id, block: b, from, to, msg: te(msg), rep, ctx: ctx(b, from, to), rule })), ...(sp.hits?.[b] ?? []).filter(([from, to]) => !(g[b] ?? []).some(([x, y]) => from < y && to > x)).map(([from, to]): M => ({ scene: id, block: b, from, to, msg: t('Unbekanntes Wort'), rep: [], ctx: ctx(b, from, to), rule: 'WORT' }))].sort((x, y) => x.from - y.from));
        } else {
          const text = bl.join('\n\n');
          const r = await api('web.languagetool', { url, text, lang });
          const starts: number[] = []; let o = 0; bl.forEach((b) => { starts.push(o); o += b.length + 2; });
          m = r.matches.filter((x: any) => !(x.rule?.category?.id === 'TYPOS' && names.has(text.slice(x.offset, x.offset + x.length).replace(/s$/, '')))).map((x: any) => { let b = starts.findLastIndex((s) => s <= x.offset); if (b < 0) b = 0; const f = x.offset - starts[b]; return { scene: id, block: b, from: f, to: f + x.length, msg: x.message, rep: x.replacements.slice(0, 5).map((y: any) => y.value), ctx: ctx(b, f, f + x.length), rule: x.rule?.id }; });
        }
        if (m.length) setRes((q) => [...(q ?? []), ...m]);
      }
    } finally { setState(''); }
  });
  // Beim Öffnen gleich die offene Szene prüfen, statt eine leere Seite zu zeigen. Nur, solange nichts ins Netz geht
  if (!erst.current && pick && eng === 'eigen') { erst.current = true; setTimeout(() => void go([pick]), 0); }
  const list = (res ?? []).filter((m) => !only || (only === 'WORT' ? m.rule === 'WORT' : m.rule !== 'WORT'));
  return <div className="stapel" style={{ maxWidth: 860 }}>
    <div className="zeile">{own && url && <Sel v={eng} on={setEng} aria-label={t('Prüfung mit')} style={{ width: 'auto' }} o={[['eigen', t('Eingebaute Prüfung')], ['lt', 'LanguageTool']]} />}<Sel v={pick} on={setPick} aria-label={t('Szene')} o={sc.map((n) => [n.id, `${placeOf(n.id)} › ${n.title}`])} /><button className="btn" disabled={!!state} onClick={() => go([pick])}>{t('Diese Szene prüfen')}</button><button className="btn haupt" disabled={!!state} onClick={() => go(sc.map((n) => n.id))}>{t('Ganzes Buch prüfen')}</button></div>
    {state ? <div className="zeile" role="status"><p className="leise fuell">{state}</p><button className="btn" onClick={() => { cancel.current = true; }}>{t('Anhalten')}</button></div>
      : !res && <p className="leise">{eng === 'eigen' ? t('Prüft Kommas, das und dass, Fälle, Groß- und Kleinschreibung und vertippte Wörter. Alles läuft auf deinem Rechner.') : t('Der Text geht an deinen LanguageTool-Server.')}</p>}
    {res && !state && !res.length && <p>{seen === 1 ? t('In „{0}“ keine Fehler gefunden.', find(pick)?.title ?? '') : t('Keine Fehler gefunden.')}</p>}
    {kinds.word > 0 && kinds.other > 0 && <div className="zeile" role="group" aria-label={t('Anzeigen')}>{([['', t('Alles'), kinds.word + kinds.other], ['G', t('Grammatik und Zeichen'), kinds.other], ['WORT', t('Unbekannte Wörter'), kinds.word]] as [string, string, number][]).map(([k, l, n]) => <button key={k} className="btn" aria-pressed={only === k} style={only === k ? { borderColor: 'var(--tinte)', color: 'var(--tinte)', fontWeight: 600 } : undefined} onClick={() => setOnly(k)}>{l} <span className="zahl">{num(n)}</span></button>)}</div>}
    <div className="liste">{list.slice(0, show).map((m, i) => <button key={i} className="eintrag" style={{ textAlign: 'left' }} onClick={() => set({ view: 'schreiben', sel: [m.scene], focus: m.scene, jump: { ...m, n: Math.random() } })}><div className="fuell"><div className="klein leise">{find(m.scene)?.title}</div><div>{m.ctx[0]}<mark style={{ background: 'var(--gelb)', color: 'var(--schrift)' }}>{m.ctx[1]}</mark>{m.ctx[2]}</div><div className="klein"><b>{m.msg}</b>{m.rep.length > 0 && <span style={{ color: 'var(--gruen)' }}> {m.rep.map((x) => shownRep(x, m.ctx[1])).join(' / ')}</span>}</div></div></button>)}</div>
    {list.length > show && <button className="btn" onClick={() => setShow(show + 200)}>{t('{0} weitere zeigen', num(Math.min(200, list.length - show)))}</button>}
  </div>;
}
function Ready() {
  const sc = useScenes();
  const comments = useStore((s) => s.comments);
  const [ch, setCh] = useState<Record<string, number> | null>(null);
  const [img, setImg] = useState<{ id: string; n: number }[]>([]);
  const [pics, setPics] = useState(false);
  const [ends, setEnds] = useState(false);
  const [rest, setRest] = useState<any[]>([]);
  const goal = Number(useStore((s) => s.settings.ziele?.words) ?? 0);
  useEffect(() => { void run(async () => {
    await flushAll();
    setCh(await api('scene.changes'));
    const d = await api<Record<string, any>>('scene.nodes', { ids: buchszenen().map((n) => n.id) });
    setPics(JSON.stringify(d).includes('"type":"image"'));
    setImg(Object.entries(d).map(([id, n]) => { let c = 0; const w = (x: any) => { if (x.type === 'image' && !x.attrs?.alt && !x.attrs?.decorative) c++; (x.content ?? []).forEach(w); }; w(n); return { id, n: c }; }).filter((x) => x.n));
    setRest((await api('refactor', { find: '\\b(TODO|XXX|FIXME)\\b|\\?\\?\\?|\\[\\.\\.\\.\\]|  ', regex: true, case: true })).hits);
  }); }, []);
  const open = Object.values(comments).filter((c: any) => !c.parent && !c.resolved).length;
  const p = project();
  const empty = sc.filter((s) => !s.n.words && s.n.compile !== false);
  const changes = Object.values(ch ?? {}).reduce((a, b) => a + b, 0);
  const [late, setLate] = useState<string[]>([]);
  useEffect(() => { void run(async () => { const w = await api<Record<string, Record<string, number>>>('codex.where'); const o = scenes(get().binder).map((n) => n.id); setEnds(Object.values(get().codex).some((e: any) => (e.states ?? []).some((x: any) => x.end))); setLate(Object.entries(get().codex).filter(([i, e]) => { const k = Math.max(-1, ...(e.states ?? []).filter((x: any) => x.end).map((x: any) => o.indexOf(x.from))); return k >= 0 && o.slice(k + 1).some((s) => w[s]?.[i]); }).map(([, e]) => e.name)); }); }, []);
  const [old, setOld] = useState<BNode[]>([]);
  useEffect(() => { void run(async () => { const { stale } = await import('../verzeichnis'); setOld(await stale()); }); }, []);
  const goals = useMemo(() => sc.filter((s) => s.n.target && s.n.words < s.n.target * 0.9), [sc]);
  const words = sc.reduce((a, s) => a + (s.n.compile === false ? 0 : s.n.words), 0);
  const L: [boolean, string, (() => void)?, string?][] = [
    ...(goal ? [[words >= goal * 0.9, t('{0} von {1} Wörtern sind geschrieben', num(words), num(goal)), () => set({ view: 'fortschritt' })] as [boolean, string, (() => void)?]] : []),
    [!!p.title && !!p.author, t('Titel und Name sind eingetragen'), () => set({ modal: { name: 'einstellungen' } })], [!!p.copyright, t('Urheber und Jahr sind eingetragen (Copyright)'), () => set({ modal: { name: 'einstellungen' } })], [!!p.isbn, t('ISBN ist eingetragen (nötig für den Buchhandel)'), () => set({ modal: { name: 'einstellungen' } })], [!!p.description, t('Beschreibung ist eingetragen'), () => set({ modal: { name: 'einstellungen' } })],
    [!empty.length, empty.length ? (empty.length === 1 ? t('Eine Szene ist noch leer') : t('{0} Szenen sind noch leer', empty.length)) : t('Keine leeren Szenen'), empty.length ? () => set({ view: 'schreiben', sel: [empty[0].n.id], focus: empty[0].n.id }) : undefined], [!open, open ? t('{0} Kommentare sind offen', open) : t('Keine offenen Kommentare'), open ? () => set({ view: 'schreiben', inspector: 'kommentare' }) : undefined],
    [!changes, changes ? t('{0} vorgeschlagene Änderungen warten', changes) : t('Keine offenen Änderungsvorschläge'), changes ? () => set({ view: 'schreiben', inspector: 'aenderungen' }) : undefined], ...(pics ? [[!img.length, img.length ? t('{0} Bilder haben keine Beschreibung', img.reduce((a, b) => a + b.n, 0)) : t('Alle Bilder haben eine Beschreibung'), img.length ? () => set({ view: 'schreiben', sel: [img[0].id], focus: img[0].id }) : undefined] as [boolean, string, (() => void)?]] : []),
    ...(old.length || scenes(get().binder).some((n) => n.verzeichnis) ? [[!old.length, old.length ? t('Passt nicht mehr zum Codex: {0}', old.map((n) => n.title).join(', ')) : t('Verzeichnisse passen zum Codex'), old.length ? () => set({ modal: { name: 'verzeichnis' } }) : undefined] as [boolean, string, (() => void)?]] : []),
    ...(!ends ? [] : [[!late.length, late.length ? t('Treten nach ihrem Ende noch auf: {0}', late.join(', ')) : t('Keine Auftritte nach dem eingetragenen Ende einer Figur'), late.length ? () => set({ view: 'codex' }) : undefined] as [boolean, string, (() => void)?]]),
    [!rest.length, rest.length ? rest.length === 1 ? t('Eine Merkstelle oder ein doppeltes Leerzeichen im Text') : t('{0} Merkstellen oder doppelte Leerzeichen im Text', rest.length) : t('Keine Merkstellen wie TODO oder ???'), rest.length ? () => { const h = rest[0]; set({ view: 'schreiben', sel: [h.scene], focus: h.scene, jump: { scene: h.scene, block: h.block, from: h.from, to: h.to, n: Math.random() } }); } : undefined], ...(sc.some((s) => s.n.target) ? [[!goals.length, goals.length ? t('{0} Szenen liegen unter ihrem Wortziel', goals.length) : t('Alle Szenen haben ihr Wortziel erreicht'), goals.length ? () => set({ view: 'schreiben', sel: [goals[0].n.id], focus: goals[0].n.id }) : undefined] as [boolean, string, (() => void)?]] : []),
  ];
  if (!ch) return <p className="leise">{t('Prüfe …')}</p>;
  // Ohne Text gibt es keine offenen Stellen. Das ist kein Verdienst und bekommt keinen Haken
  if (!words) L.splice(0, L.length, ...L.filter((x) => !x[0] || x[1] === t('Titel und Name sind eingetragen') || x[1] === t('Urheber und Jahr sind eingetragen (Copyright)') || x[1] === t('ISBN ist eingetragen (nötig für den Buchhandel)') || x[1] === t('Beschreibung ist eingetragen')));
  return <div className="stapel" style={{ maxWidth: 640 }}><h3>{t('{0} von {1} Punkten sind erledigt', L.filter((x) => x[0]).length, L.length)}</h3><div className="liste">{L.map(([ok, l, f], i) => <div key={i} className="eintrag" style={{ cursor: 'default' }}><b style={{ color: ok ? 'var(--gruen)' : 'var(--p3)', width: 16 }}>{ok ? '✓' : '○'}</b><span className="fuell">{l}</span>{!ok && f && <button className="btn" onClick={f}>{t('Ansehen')}</button>}</div>)}</div><button className="btn haupt" style={{ justifySelf: 'start' }} onClick={() => set({ view: 'ausgabe' })}>{t('Zur Ausgabe')}</button></div>;
}
export { setPrefs };
