import { ChevronLeft, ChevronRight, FileDown } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { api } from '../api';
import { dt, komma, num, t } from '../i18n';
import { age, dayNo } from '../calendar';
import { flushAll, get, patch, project, run, set, useStore, type BNode } from '../store';
import { figures, lines, places } from '../ui/Inspector';
import { Check, Edit, F, IB, Sel } from '../ui/kit';
import { target } from '../target';
import { useScenes } from './Plot';
import { styleOpts } from './StylePanel';

/** Questions to every scene. The answers are on the scene and never appear in the book. */
export const ASK: [string, string, string][] = [
  ['ziel', 'Was will die Hauptfigur in dieser Szene?', 'Zum Beispiel: Sie will, dass er zugibt, wo der Schlüssel ist.'],
  ['konflikt', 'Was steht im Weg?', 'Zum Beispiel: Er lügt, und sie merkt es zu spät.'],
  ['einsatz', 'Was steht auf dem Spiel?', 'Zum Beispiel: Ohne Schlüssel verliert sie das Haus.'],
  ['wandel', 'Was ist am Ende anders als am Anfang?', 'Zum Beispiel: Sie weiß jetzt, dass er Angst hat.'],
  ['haken', 'Warum liest man weiter?', 'Zum Beispiel: Im Keller brennt Licht.'],
];
export const END: [string, string][] = [['', 'Noch offen'], ['ja-aber', 'Ja, aber es kostet etwas'], ['nein', 'Nein'], ['nein-und', 'Nein, und es wird schlimmer'], ['ja', 'Ja']];
const filled = (n: BNode) => [...ASK.map(([k]) => !!String(n[k] ?? '').trim()), !!n.ausgang, !!n.pov].filter(Boolean).length;
const ALL = ASK.length + 2;
type Find = { text: string; ids: string[] };
/** abnormalities, which can be seen from the information and lengths. */
function check(sc: { n: BNode; ch: string }[], where: Record<string, Record<string, number>>): Find[] {
  const o: Find[] = [];
  const cx = get().codex;
  const w = sc.filter((s) => s.n.words > 0);
  const add = (text: string, l: BNode[]) => { if (l.length) o.push({ text, ids: l.map((n) => n.id) }); };
  add(t('Noch offen: Was steht im Weg?'), sc.filter(({ n }) => n.ziel && !n.konflikt).map((s) => s.n));
  add(t('Noch offen: Was ändert sich in der Szene?'), sc.filter(({ n }) => n.ziel && n.konflikt && !n.wandel).map((s) => s.n));
  add(t('Die Figur bekommt, was sie will, und zwar umsonst'), sc.filter(({ n }) => n.ausgang === 'ja').map((s) => s.n));
  if (w.length > 5) {
    const mid = [...w].sort((a, b) => a.n.words - b.n.words)[Math.floor(w.length / 2)].n.words;
    add(t('Mehr als dreimal so lang wie üblich in deinem Buch'), w.filter((s) => s.n.words > mid * 3 && s.n.words > 800).map((s) => s.n));
  }
  // Five scenes in a row without changing the tension
  for (let i = 0; i + 5 <= sc.length; i++) {
    const r = sc.slice(i, i + 5);
    if (r.every((s) => s.n.tension != null && s.n.tension === r[0].n.tension)) { let e = i + 5; while (e < sc.length && sc[e].n.tension === r[0].n.tension) e++; add(t('Die Spannung bleibt über {0} Szenen gleich', e - i), sc.slice(i, e).map((s) => s.n)); i = e; }
  }
  for (let i = 0; i + 4 <= sc.length; i++) {
    const p = sc[i].n.place;
    if (!p) continue;
    let e = i + 1;
    while (e < sc.length && sc[e].n.place === p) e++;
    if (e - i >= 4) add(t('{0} Szenen nacheinander am selben Ort: {1}', e - i, cx[p]?.name ?? ''), sc.slice(i, e).map((s) => s.n));
    i = Math.max(i, e - 1);
  }
  // Before birth or after death
  for (const [id, e] of Object.entries(cx) as [string, any][]) {
    if (!e.born && !e.died) continue;
    add(t('{0} lebt zu dieser Zeit nicht', e.name), // You can talk about the dead. It is only noticeable if someone occurs before you are born or tells you after you die.
    sc.filter(({ n }) => n.date && ((e.born && (where[n.id]?.[id] || n.pov === id) && (age(e.born, n.date) ?? 0) < 0) || (e.died && n.pov === id && dayNo(n.date) > dayNo(e.died) + 1))).map((s) => s.n));
  }
  // Main characters who disappear long
  const gap = Math.max(6, Math.round(sc.length * 0.25));
  for (const [id, e] of Object.entries(cx) as [string, any][]) {
    if ((e.kind ?? 'figur') !== 'figur' || !e.main) continue;
    const at = sc.map((s, i) => (where[s.n.id]?.[id] || s.n.pov === id ? i : -1)).filter((i) => i >= 0);
    for (let k = 1; k < at.length; k++) if (at[k] - at[k - 1] > gap) add(t('{0} fehlt {1} Szenen lang', e.name, at[k] - at[k - 1] - 1), sc.slice(at[k - 1] + 1, at[k]).map((s) => s.n));
  }
  return o;
}
/** Tension and mood over the whole book, including the length of each scene. */
function Arc({ sc, cur, pick }: { sc: ReturnType<typeof useScenes>; cur?: string; pick: (id: string) => void }) {
  const W = 1000, H = 150;
  const X = (s: (typeof sc)[number]) => ((s.from + s.to) / 2 / 100) * W;
  const line = (f: (n: BNode) => number | null | undefined, lo: number, hi: number) => sc.filter((s) => f(s.n) != null).map((s) => `${X(s).toFixed(1)},${(H - 8 - ((f(s.n)! - lo) / (hi - lo)) * (H - 20)).toFixed(1)}`).join(' ');
  const T = line((n) => n.tension, 0, 10);
  const V = line((n) => n.valence, -5, 5);
  const max = Math.max(1, ...sc.map((s) => s.n.words));
  const leer = sc.filter((s) => s.n.tension != null).length < 2 && sc.filter((s) => s.n.valence != null).length < 2;
  if (leer) return <div className="hinweis-gross"><p>{t('Hier entsteht die Spannungskurve deines Buchs. Stell dafür rechts bei jeder Szene ein, wie spannend sie ist. Ab zwei Szenen siehst du die Kurve.')}</p></div>;
  return <figure className="bogenbild"><span aria-hidden>{[t('viel'), t('mittel'), t('wenig'), t('Länge')].map((x) => <small key={x}>{x}</small>)}</span><svg viewBox={`0 0 ${W} ${H + 34}`} preserveAspectRatio="none" style={{ width: '100%', height: 190, display: 'block' }} role="img" aria-label={t('Spannung, Stimmung und Szenenlängen im Verlauf')}>
    {[0, 0.5, 1].map((y) => <line key={y} x1={0} x2={W} y1={8 + y * (H - 20)} y2={8 + y * (H - 20)} stroke="var(--linie)" vectorEffect="non-scaling-stroke" />)}
    {sc.map((s) => { const w = Math.max(1.5, ((s.to - s.from) / 100) * W - 2); return <g key={s.n.id} style={{ cursor: 'pointer' }} onClick={() => pick(s.n.id)}><title>{`${s.n.title}: ${num(s.n.words)} ${t('Wörter')}`}</title><rect x={(s.from / 100) * W + 1} y={0} width={w} height={H + 34} fill={cur === s.n.id ? 'var(--tinte2)' : 'transparent'} opacity={0.7} /><rect x={(s.from / 100) * W + 1} y={H + 32 - (s.n.words / max) * 26} width={w} height={(s.n.words / max) * 26} rx={1} fill="color-mix(in srgb, var(--leise) 55%, transparent)" /></g>; })}
    {V && <polyline points={V} fill="none" stroke="var(--p3)" strokeWidth={2} strokeDasharray="5 5" vectorEffect="non-scaling-stroke" strokeLinejoin="round" pointerEvents="none" />}
    {T && <polyline points={T} fill="none" stroke="var(--tinte)" strokeWidth={2.5} vectorEffect="non-scaling-stroke" strokeLinejoin="round" pointerEvents="none" />}
  </svg><figcaption className="zeile klein leise" style={{ gap: 18, marginTop: 4, flexWrap: 'wrap' }}><span className="zeile" style={{ gap: 6 }}><i style={{ width: 18, height: 3, background: 'var(--tinte)' }} />{t('Spannung')}</span><span className="zeile" style={{ gap: 6 }}><i style={{ width: 18, borderTop: '2px dashed var(--p3)' }} />{t('Stimmung, oben gut, unten schlecht')}</span><span className="zeile" style={{ gap: 6 }}><i style={{ width: 9, height: 11, background: 'color-mix(in srgb, var(--leise) 55%, transparent)' }} />{t('Länge der Szenen')}</span></figcaption></figure>;
}
/** Tempo per chapter: dialog, set length and paragraph length. */
function Pace({ sc }: { sc: ReturnType<typeof useScenes> }) {
  const [r, setR] = useState<Record<string, any>>({});
  const w = sc.filter((s) => s.n.words > 0);
  useEffect(() => { let off = false; void run(async () => { await flushAll(); for (const s of w) { if (off) return; const x = await api('style.analyze', { ids: [s.n.id], opts: styleOpts() }); if (!off) setR((o) => ({ ...o, [s.n.id]: x.metrics })); } }); return () => { off = true; }; }, []); // eslint-disable-line
  const ch: { name: string; id: string; w: number; d: number; s: number; n: number }[] = [];
  for (const s of w) { const m = r[s.n.id]; if (!m) continue; if (ch.at(-1)?.name !== s.ch) ch.push({ name: s.ch, id: s.n.id, w: 0, d: 0, s: 0, n: 0 }); const c = ch.at(-1)!; const words = Math.max(1, m.words); c.w += words; c.d += (m.dialogue <= 1 ? m.dialogue : m.dialogue / 100) * words; c.s += m.avg_sentence * words; c.n += words; }
  if (!ch.length) return <p className="leise">{t('Prüfe …')}</p>;
  const avg = ch.reduce((a, c) => a + c.s, 0) / ch.reduce((a, c) => a + c.n, 0);
  const mid = [...ch].sort((a, b) => a.w - b.w)[Math.floor(ch.length / 2)].w;
  // Short sentences, a lot of dialogue and short chapters read themselves quickly
  const speed = (c: (typeof ch)[number]) => (avg - c.s / c.n) / avg + (c.d / c.n - 0.3) * 0.9 + Math.max(-0.4, Math.min(0.4, (mid - c.w) / Math.max(1, mid))) * 0.4;
  const word = (x: number) => (x > 0.3 ? t('schnell') : x > 0.08 ? t('zügig') : x > -0.15 ? t('gleichmäßig') : x > -0.35 ? t('ruhig') : t('langsam'));
  return <div className="stapel"><p style={{ maxWidth: '68ch' }}>{t('Kurze Sätze und viel Dialog lesen sich schnell, lange Beschreibungen ruhig. Beides ist gut. Achte darauf, dass es sich abwechselt und der Höhepunkt nicht das langsamste Kapitel ist.')}</p>
    <table className="tabelle"><thead><tr><th>{t('Kapitel')}</th><th style={{ width: '34%' }}>{t('Anteil Dialog')}</th><th className="zahl">{t('Wörter je Satz')}</th><th className="zahl">{t('Wörter')}</th><th>{t('Tempo')}</th></tr></thead><tbody>{ch.map((c) => <tr key={c.id}><td><button className="btn leicht" style={{ minHeight: 28, padding: '2px 8px' }} onClick={() => set({ view: 'schreiben', sel: [c.id], focus: c.id })}>{c.name || t('Ohne Titel')}</button></td><td><span className="zeile"><span className="balken fuell" style={{ height: 9 }}><i style={{ width: `${(c.d / c.n) * 100}%` }} /></span><span className="zahl klein" style={{ width: 40 }}>{Math.round((c.d / c.n) * 100)} %</span></span></td><td className="zahl">{(c.s / c.n).toFixed(1).replace('.', komma())}</td><td className="zahl">{num(c.w)}</td><td>{word(speed(c))}</td></tr>)}</tbody></table></div>;
}
export function Story() {
  const sc = useScenes();
  const focus = useStore((s) => s.focus);
  const codex = useStore((s) => s.codex);
  const plot = useStore((s) => s.plot);
  const [where, setWhere] = useState<Record<string, Record<string, number>>>({});
  const [only, setOnly] = useState<Find | null>(null);
  const [tab, setTab] = useState('szenen');
  useEffect(() => { void run(async () => { await flushAll(); setWhere(await api('codex.where')); }); }, [codex]);
  const finds = useMemo(() => check(sc, where), [sc, where]);
  const list = only ? sc.filter((s) => only.ids.includes(s.n.id)) : sc;
  const i = Math.max(0, list.findIndex((s) => s.n.id === focus));
  const cur = list[i]?.n;
  const go = (id: string) => set({ sel: [id], focus: id });
  const full = sc.filter((s) => filled(s.n) === ALL).length;
  const report = () => run(async () => {
    const f = await target('pdf', ` ${t('Szenenanalyse')}`);
    if (!f) return;
    const name = (id?: string) => (id && codex[id]?.name) || '';
    await api('export.report', { path: f, doc: { title: t('Szenenanalyse'), sub: `${project().title ?? ''}, ${dt(Date.now(), false)}`, foot: project().title ?? '', lang: project().lang ?? 'de', blocks: [
      ...(sc.some((s) => s.n.tension != null) ? [{ h: t('Spannung') }, { line: sc.filter((s) => s.n.tension != null).map((s) => s.n.tension) }] : []),
      ...(finds.length ? [{ h: t('Auffällig') }, { table: { head: [t('Was'), t('Szenen')], cols: [2, 3], rows: finds.map((x) => [x.text, x.ids.map((y) => sc.find((s) => s.n.id === y)?.n.title).join(', ').slice(0, 400)]) } }] : []),
      ...sc.flatMap((s) => [{ h: `${s.ch ? `${s.ch}: ` : ''}${s.n.title}` }, { facts: [[t('Umfang'), `${num(s.n.words)} ${t('Wörter')}`], [t('Perspektive'), name(s.n.pov)], [t('Ort'), name(s.n.place)], ...ASK.map(([k, q]) => [t(q), String(s.n[k] ?? '')]), [t('Wie geht es aus?'), s.n.ausgang ? t(END.find((x) => x[0] === s.n.ausgang)?.[1] ?? '') : '']].filter((x) => x[1]) }]),
    ] } });
    const { toast } = await import('../store');
    toast(t('Gespeichert: {0}', f));
  });
  if (!sc.length) return <div className="leer"><h2>{t('Noch keine Szenen')}</h2><p>{t('Hier prüfst du später, ob jede Szene etwas verändert und die Spannung trägt.')}</p><button className="btn haupt" onClick={() => set({ view: 'schreiben' })}>{t('Zum Schreiben')}</button></div>;
  return (
    <div className="handlung">
      <div className="ansicht stapel" style={{ gap: 18 }}>
        <div className="zeile" style={{ flexWrap: 'wrap' }}><div style={{ flex: '1 1 340px' }}><h2>{t('Trägt die Handlung?')}</h2><p className="leise" style={{ maxWidth: '66ch', marginTop: 4 }}>{t('Vom Großen zum Kleinen: Was du hier noch streichst oder umstellst, musst du später nicht mehr verbessern.')}</p></div>
          <nav className="reiter" role="tablist">{[['szenen', t('Szenen')], ['tempo', t('Tempo')]].map(([k, l]) => <button key={k} role="tab" aria-selected={tab === k} onClick={() => setTab(k)}>{l}</button>)}</nav><button className="btn" onClick={() => void report()}><FileDown size={16} />{t('Als PDF')}</button></div>
        {tab === 'tempo' ? <Pace sc={sc} /> : <>
          <Arc sc={sc} cur={cur?.id} pick={go} />
          <div className="stapel" style={{ gap: 7 }}><h3>{finds.length ? t('Das fällt auf') : t('Bisher fällt nichts auf')}</h3>
            {!finds.length && <p className="leise">{full < sc.length ? t('Je mehr Fragen du rechts beantwortest, desto mehr kann das Programm vergleichen.') : t('Jede Szene hat ein Ziel, einen Widerstand und eine Veränderung.')}</p>}
            <div className="stellen">{finds.map((f) => <button key={f.text} aria-pressed={only?.text === f.text} onClick={() => { const on = only?.text === f.text; setOnly(on ? null : f); if (!on) go(f.ids[0]); }}><span className="fuell">{f.text}</span><span className="zahl">{f.ids.length}</span></button>)}</div></div>
          <div className="einspalt-tabelle"><table className="tabelle"><thead><tr><th>{t('Szene')}</th><th>{t('Ziel')}</th><th>{t('Widerstand')}</th><th>{t('Ausgang')}</th><th style={{ width: 92 }}>{t('Beantwortet')}</th></tr></thead><tbody>{list.map(({ n, ch }) => <tr key={n.id} className={n.id === cur?.id ? 'jetzt' : ''} onClick={() => go(n.id)} style={{ cursor: 'pointer' }}><td style={{ padding: '7px 10px' }}><button className="titel" onClick={() => go(n.id)}>{n.title}</button><div className="klein leise">{ch}</div></td><td className="klein">{String(n.ziel ?? '')}</td><td className="klein">{String(n.konflikt ?? '')}</td><td className="klein">{n.ausgang ? t(END.find((x) => x[0] === n.ausgang)?.[1] ?? '') : ''}</td><td><span className="balken" style={{ display: 'block', width: 76 }} title={t('{0} von {1}', filled(n), ALL)}><i style={{ width: `${(filled(n) / ALL) * 100}%`, background: filled(n) === ALL ? 'var(--gruen)' : undefined }} /></span></td></tr>)}</tbody></table></div>
        </>}
      </div>
      {cur && tab === 'szenen' && <aside className="fund" key={cur.id} aria-label={t('Fragen an die Szene')}>
        <div className="zeile"><div className="fuell" style={{ minWidth: 0 }}><b className="kurz" style={{ display: 'block' }}>{cur.title}</b><span className="klein leise">{t('Szene {0} von {1}', i + 1, list.length)}</span></div><IB title={t('Vorige Szene')} disabled={!i} onClick={() => go(list[i - 1].n.id)}><ChevronLeft size={17} /></IB><IB title={t('Nächste Szene')} disabled={i >= list.length - 1} onClick={() => go(list[i + 1].n.id)}><ChevronRight size={17} /></IB></div>
        <F l={t('Aus wessen Sicht?')}><Sel v={cur.pov ?? ''} on={(v) => patch(cur.id, { pov: v || null })} o={[['', t('Niemand Bestimmtes')], ...figures().map(([k, e]) => [k, e.name] as [string, string])]} /></F>
        {ASK.map(([k, q, eg]) => <F key={k} l={t(q)}><Edit area rows={2} value={cur[k] as string} placeholder={t(eg)} onSave={(v) => patch(cur.id, { [k]: v || null })} /></F>)}
        <F l={t('Bekommt die Figur, was sie will?')}><Sel v={String(cur.ausgang ?? '')} on={(v) => patch(cur.id, { ausgang: v || null })} o={END.map(([k, l]) => [k, t(l)])} /></F>
        <F l={cur.tension != null ? t('Spannung: {0} von 10', cur.tension) : t('Spannung: noch nicht eingestellt')}><input type="range" className={cur.tension == null ? 'unbestimmt' : undefined} min={0} max={10} value={cur.tension ?? 5} onChange={(e) => void patch(cur.id, { tension: +e.target.value })} /></F>
        {places().length > 0 && <F l={t('Ort')}><Sel v={cur.place ?? ''} on={(v) => patch(cur.id, { place: v || null })} o={[['', '–'], ...places().map(([k, e]) => [k, e.name] as [string, string])]} /></F>}
        {Object.keys(plot).length > 0 && lines().map(([k, e]) => <Check key={k} l={e.name ?? ''} v={(cur.lines ?? []).includes(k)} on={(on) => patch(cur.id, { lines: on ? [...(cur.lines ?? []), k] : (cur.lines ?? []).filter((x) => x !== k) })} />)}
        <button className="btn" onClick={() => set({ view: 'schreiben' })}>{t('Szene lesen')}</button>
      </aside>}
    </div>
  );
}
