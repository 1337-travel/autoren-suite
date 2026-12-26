import { ArrowRight, BookOpen, ChevronDown, Flag, LibraryBig, NotebookPen, RefreshCw } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { api } from '../api';
import { komma, num, t } from '../i18n';
import { act, flushAll, project, put, run, set, toast, useStore } from '../store';
import { fail, genreName } from '../laeden';
import { vorbild } from '../vorbilder';
import { away, band, EDGE, GENUG, GENUG_VERLAUF, VIELE, GROUPS, goals, inGoal, loadShelf, metric, metricsFor, quant, rank, references, setGoal, show, unit, useShelf, type Band, type Buch, type M, type Profil } from '../lernen';
import { openBooks } from '../ui/BookShop';
import { useSheet } from '../papier';
import { F, Sel } from '../ui/kit';

type Teil = { id: string; t?: string; kap?: string; w: number; z: Record<string, number> };
type Rand = { id: string; nr: number; kap?: string; t: string; a: string[]; e: string[]; aa: number; ea: number };
type Mein = { profil: Profil; kapitel: Teil[]; szenen: Teil[]; sprache: string; raender: Rand[] };
type Satz = { key: string; name: string; books: Buch[]; solo: boolean };
const TABS: [string, string][] = [['ueberblick', 'Überblick'], ['verlauf', 'Verlauf'], ['neben', 'Nebeneinander'], ['raender', 'Anfänge und Enden'], ['lesen', 'Lesen wie ein Autor'], ['ueben', 'Üben']];
const openScene = (id: string) => set({ view: 'schreiben', sel: [id], focus: id });
/** Ein Text landet als Notiz in der Recherche. */
async function keep(title: string, paras: string[]) {
  const { folder } = await import('./Research');
  const id = await act('node.create', { kind: 'note', parent: await folder(), title });
  if (!id) return;
  await run(() => api('scene.set', { id, doc: { type: 'doc', content: paras.filter((p) => p.trim()).map((p) => ({ type: 'paragraph', content: [{ type: 'text', text: p }] })) } }));
  toast(t('Liegt in der Recherche: {0}', title));
}

/** Das eigene Buch neben anderen: messen, sehen, nachmachen. */
export function Compare() {
  const want = useStore((s) => s.vergleichTab);
  const [tab, setTab] = useState(want ?? 'ueberblick');
  useEffect(() => { if (want) { setTab(want); set({ vergleichTab: undefined }); } }, [want]);
  const shelf = useShelf();
  const conf = useStore((s) => s.settings.vergleich) ?? {};
  const type = project().archetype ?? 'roman';
  const [refs, setRefs] = useState<Buch[]>([]);
  const [me, setMe] = useState<Mein | null>(null);
  const [busy, setBusy] = useState(false);
  const measure = () => { setBusy(true); void (async () => { await flushAll(); setMe(await api('vergleich.mein', { raender: true })); })().catch(fail).finally(() => setBusy(false)); };
  useEffect(() => { void loadShelf().catch(fail); void references().then(setRefs).catch(fail); measure(); }, []); // eslint-disable-line
  const lang = (me?.sprache ?? project().lang ?? 'de').slice(0, 2);
  const mine = useMemo(() => Object.entries(shelf).map(([id, b]) => ({ ...b, id })).filter((b) => (!conf.regal || conf.regal.includes(b.id)) && b.sprache === lang && (b.profil.z.laenge ?? 0) >= 2000), [shelf, conf.regal, lang]);
  const kurz = Object.entries(shelf).filter(([id, b]) => (!conf.regal || conf.regal.includes(id)) && b.sprache === lang && (b.profil.z.laenge ?? 0) < 2000).length;
  const std = useMemo(() => refs.filter((b) => b.sprache === lang && (type === 'drehbuch' ? b.genre === 'drama' : b.genre !== 'drama')), [refs, lang, type]);
  const sets = useMemo(() => {
    const o: Satz[] = [];
    if (mine.length) o.push({ key: 'regal', name: t('Mein Regal ({0} Bücher)', mine.length), books: mine, solo: mine.length === 1 });
    const g = new Map<string, Buch[]>();
    mine.forEach((b) => b.genre && g.set(b.genre, [...(g.get(b.genre) ?? []), b]));
    g.forEach((l, k) => { if (l.length > 2 && l.length < mine.length) o.push({ key: `g:${k}`, name: t('{0} aus dem Regal ({1})', genreName(k), l.length), books: l, solo: false }); });
    if (std.length) o.push({ key: 'ref', name: type === 'drehbuch' ? t('{0} klassische Theaterstücke', std.length) : t('{0} freie Romane von 1840 bis 1920', std.length), books: std, solo: false });
    mine.forEach((b) => o.push({ key: b.id!, name: `${b.titel}${b.autor ? `, ${b.autor}` : ''}`, books: [b], solo: true }));
    [...std].sort((a, b) => a.autor.localeCompare(b.autor)).forEach((b) => o.push({ key: b.id!, name: `${b.autor}: ${b.titel}${b.jahr ? ` (${b.jahr})` : ''}`, books: [b], solo: true }));
    return o;
  }, [mine, std, type]);
  const cur = sets.find((s) => s.key === conf.mit) ?? sets.find((s) => s.key === 'regal' && s.books.length >= 3) ?? sets.find((s) => s.key === 'ref') ?? sets[0];
  const opt = (k: (s: Satz) => boolean) => sets.filter(k).map((s) => <option key={s.key} value={s.key}>{s.name}</option>);
  return <><div className="ansicht-kopf"><h2>{t('Vergleichen und lernen')}</h2><nav className="reiter" role="tablist" style={{ height: 34 }}>{TABS.map(([k, l]) => <button key={k} role="tab" aria-selected={tab === k} onClick={() => setTab(k)}>{t(l)}</button>)}</nav></div>
    <div className="ansicht vergleich" key={tab}>
      {(tab === 'ueberblick' || tab === 'verlauf') && !!me && me.profil.z.laenge >= (tab === 'ueberblick' ? GENUG : GENUG_VERLAUF) && <div className="womit"><label className="zeile"><span>{t('Vergleichen mit')}</span><select value={cur?.key ?? ''} onChange={(e) => void put('settings', 'vergleich', { mit: e.target.value })}><optgroup label={t('Gruppen')}>{opt((s) => !s.solo && !s.key.startsWith('v:'))}</optgroup>{mine.length > 0 && <optgroup label={t('Ein Buch aus dem Regal')}>{opt((s) => s.solo && !s.key.startsWith('v:'))}</optgroup>}<optgroup label={t('Ein freier Klassiker')}>{opt((s) => s.key.startsWith('v:'))}</optgroup></select></label><button className="btn" onClick={() => openBooks({ tab: mine.length ? 'regal' : 'finden' })}><LibraryBig size={15} />{t('Bücher holen')}</button><button className="btn leicht" disabled={busy} onClick={measure}><RefreshCw size={14} />{busy ? t('Messe dein Buch …') : t('Neu messen')}</button>{kurz > 0 && cur?.key === 'regal' && <span className="klein leise">{kurz === 1 ? t('1 Buch im Regal hat unter 2.000 Wörter und zählt nicht mit.') : t('{0} Bücher im Regal haben unter 2.000 Wörter und zählen nicht mit.', kurz)}</span>}</div>}
      {!me ? <p className="leise">{t('Messe dein Buch …')}</p> : (me.profil.z?.laenge ?? 0) < (tab === 'ueberblick' ? GENUG : tab === 'verlauf' ? GENUG_VERLAUF : 0) ? <TooShort have={me.profil.z?.laenge ?? 0} need={tab === 'ueberblick' ? GENUG : GENUG_VERLAUF} go={setTab} />
        : tab === 'ueberblick' ? cur && <Overview me={me} s={cur} type={type} shelf={mine} />
          : tab === 'verlauf' ? cur && <Course me={me} s={cur} />
            : tab === 'neben' ? <Beside me={me} shelf={mine} lang={lang} />
              : tab === 'raender' ? <Edges me={me} shelf={mine} />
                : tab === 'lesen' ? <Study shelf={Object.entries(shelf).map(([id, b]) => ({ ...b, id }))} />
                  : <Practice shelf={mine} lang={lang} me={me} />}
    </div></>;
}
/** Zu wenig Text: lieber nichts zeigen als Zufall. */
function TooShort({ have, need, go }: { have: number; need: number; go: (t: string) => void }) {
  return <div className="leer-hinweis"><h3>{t('Dafür ist dein Buch noch zu kurz')}</h3><p>{t('Du hast {0} Wörter geschrieben. Ab {1} Wörtern sagen die Zahlen etwas über deinen Stil. Vorher wären sie Zufall.', num(have), num(need))}</p><span className="balken" style={{ width: 260 }}><i style={{ width: `${Math.max(2, (have / need) * 100)}%` }} /></span><p>{t('Das geht jetzt schon:')}</p><div className="zeile" style={{ justifyContent: 'center', flexWrap: 'wrap' }}><button className="btn" onClick={() => go('neben')}>{t('Zwei Texte nebeneinander')}</button><button className="btn" onClick={() => go('lesen')}>{t('Lesen wie ein Autor')}</button><button className="btn" onClick={() => go('ueben')}>{t('Üben')}</button></div></div>;
}
// ---------- Überblick ----------
function Track({ m, b, x, solo, name, goal }: { m: M; b: Band; x: number; solo: boolean; name: string; goal?: { lo: number; hi: number } }) {
  const w = Math.max(b.hi - b.lo, Math.abs(b.mid) * 0.15, 0.5);
  const lo = Math.min(x, goal?.lo ?? x, Math.max(Math.min(...b.v), b.lo - w * 0.8));
  const hi = Math.max(x, goal?.hi ?? x, Math.min(Math.max(...b.v), b.hi + w * 0.8));
  const pad = Math.max((hi - lo) * 0.06, 0.01);
  const X = (v: number) => `${Math.max(0, Math.min(100, ((v - lo + pad) / (hi - lo + 2 * pad)) * 100))}%`;
  const dots = b.v.filter((v) => v >= lo && v <= hi);
  return <span className="spur" role="img" aria-label={t('{0}: dein Buch {1}, {2} {3}', t(m.n), show(m, x), solo ? name : t('üblich'), solo ? show(m, b.mid) : `${show(m, b.lo)} – ${show(m, b.hi)}`)}>
    {b.v.length > 2 && <><i className="zone" style={{ left: X(b.lo), right: `calc(100% - ${X(b.hi)})` }} />{b.v.length >= VIELE && <i className="kern" style={{ left: X(b.q1), right: `calc(100% - ${X(b.q3)})` }} />}</>}
    {goal && <i className="zielzone" style={{ left: X(goal.lo), right: `calc(100% - ${X(goal.hi)})` }} />}
    {dots.length <= 40 && dots.map((v, i) => <i key={i} className="punkt" style={{ left: X(v) }} />)}
    <i className="mitte" style={{ left: X(b.mid) }} /><i className="ich" style={{ left: X(x) }} /></span>;
}
const range = (m: M, b: Band, s: Satz) => (s.solo ? t('dort {0}', show(m, b.mid)) : b.v.length < VIELE ? t('im Regal {0} bis {1}', show(m, b.lo), show(m, b.hi)) : t('üblich {0} bis {1}', show(m, b.lo), show(m, b.hi)));
function Overview({ me, s, type, shelf }: { me: Mein; s: Satz; type: string; shelf: Buch[] }) {
  const [on, setOn] = useState<string | null>(null);
  const z = me.profil.z;
  const ms = metricsFor(type).filter((m) => z[m.k] !== undefined);
  const g = useStore((x) => x.settings.vergleich?.ziele) ?? {};
  const rows = useMemo(() => ms.map((m) => ({ m, b: band(s.books, m.k) })).filter((r): r is { m: M; b: Band } => !!r.b), [s, me]); // eslint-disable-line
  const old = !s.solo && s.key === 'ref';
  // Nur, was deutlich danebenliegt. Gegen hundert Jahre alte Romane zählt nicht, was heute ohnehin anders ist
  const odd = rows.map((r) => ({ ...r, a: s.solo ? (z[r.m.k] - r.b.mid) / Math.max(Math.abs(r.b.mid) * 0.5, 1) : away(r.b, z[r.m.k], r.m.e === 'x' ? 4 : 1) })).filter((r) => Math.abs(r.a) > (s.solo ? 0.5 : 0.2) && !['ich', 'praesens', 'schmecken'].includes(r.m.k) && !(old && r.m.heute === (r.a > 0 ? 'mehr' : 'weniger'))).sort((a, b) => Math.abs(b.a) - Math.abs(a.a)).slice(0, 4);
  const few = !s.solo && s.books.length < 5;
  const jump = (k: string) => { setOn(k); setTimeout(() => document.getElementById(`mk-${k}`)?.scrollIntoView({ block: 'center', behavior: 'smooth' }), 40); };
  return <div className="ueberblick">
    <section className="faellt-auf"><h3>{odd.length ? t('Das fällt auf') : few ? t('Noch zu wenige Bücher') : t('Nichts fällt stark aus dem Rahmen')}</h3>
      {odd.length ? <div className="karten-reihe">{odd.map((r) => <button key={r.m.k} data-tipp={t(r.m.n)} onClick={() => jump(r.m.k)}><b>{t(r.m.n)}</b><span className="grosszahl">{show(r.m, z[r.m.k])}<small>{unit(r.m)}</small></span><span className="klein leise">{range(r.m, r.b, s)}</span><span>{t(r.a > 0 ? r.m.mehr : r.m.weniger)}</span></button>)}</div> : <p>{few ? t('Ab fünf Büchern im Regal zeigt dir das Programm hier, was an deinem Buch auffällt.') : t('Kein Wert liegt weit daneben. Einzelne liegen knapp außerhalb, das siehst du unten in den Zeilen.')}</p>}
      <p className="klein leise">{t('Anders ist nicht falsch. Hier siehst du, wo du abweichst. Ob das Absicht ist, weißt nur du.')}{old ? ` ${t('Diese Romane sind über hundert Jahre alt, damals waren Sätze und Kapitel länger. Für ein heutiges Buch hol dir heutige Bücher ins Regal.')}` : ''}</p></section>
    {Object.keys(g).length > 0 && <Aims me={me} jump={jump} />}
    <div className="legende klein leise" aria-hidden><span><i className="ich" />{t('dein Buch')}</span>{!s.solo && s.books.length > 2 && <span><i className="zone" />{s.books.length < VIELE ? t('vom kleinsten bis zum größten Wert im Regal') : t('acht von zehn Büchern')}</span>}<span><i className="mitte" />{s.solo ? s.books[0].titel : t('die Mitte')}</span></div>
    {GROUPS.filter((x) => rows.some((r) => r.m.g === x)).map((x) => <section key={x}><h3>{t(x)}</h3>{rows.filter((r) => r.m.g === x).map(({ m, b }) => <div key={m.k} id={`mk-${m.k}`} className="wertzeile" data-an={on === m.k || undefined}><button data-tipp={t(m.n)} aria-expanded={on === m.k} onClick={() => setOn(on === m.k ? null : m.k)}><span className="name">{t(m.n)}{g[m.k] && <Flag size={13} aria-label={t('Ziel gesetzt')} />}</span><Track m={m} b={b} x={z[m.k]} solo={s.solo} name={s.books[0].titel} goal={g[m.k]} /><span className="wert"><b>{show(m, z[m.k])}</b><small>{unit(m)}</small></span><span className="klein leise" title={s.solo ? undefined : rank(b, z[m.k])}>{range(m, b, s)}{old && m.heute && z[m.k] !== undefined && (m.heute === 'mehr' ? z[m.k] > b.hi : z[m.k] < b.lo) ? ` (${t('heute normal')})` : ''}</span><ChevronDown size={16} className="klapp" aria-hidden /></button>{on === m.k && <More m={m} b={b} me={me} s={s} shelf={shelf} />}</div>)}</section>)}
  </div>;
}
function More({ m, b, me, s, shelf }: { m: M; b: Band; me: Mein; s: Satz; shelf: Buch[] }) {
  const x = me.profil.z[m.k];
  const [ex, setEx] = useState<any[] | null>(null);
  const [load, setLoad] = useState(false);
  const goal = goals()[m.k];
  const up = x >= b.mid;
  const src = s.books.some((y) => y.art !== 'vorbild') ? s.books.filter((y) => y.art !== 'vorbild') : shelf;
  // Beispiele in die Richtung, in die der Vergleich zeigt
  const find = async () => { setLoad(true); try { setEx(await api('buecher.stellen', { ids: src.map((y) => y.id), was: m.k, hoch: !up, n: 4 })); } catch (e) { fail(e); } setLoad(false); };
  const units = (me.kapitel.length > 2 ? me.kapitel : me.szenen).filter((k) => k.z[m.k] !== undefined && k.w >= 200);
  const far = [...units].map((k) => ({ k, v: k.z[m.k] })).sort((p, q) => (up ? q.v - p.v : p.v - q.v)).slice(0, 6);
  const max = Math.max(...far.map((f) => f.v), b.hi, 0.01);
  return <div className="mehr">
    <div className="stapel"><p>{t(m.was)}</p>{s.solo ? null : <p className="klein leise">{t('Dein Buch liegt hier {0}.', rank(b, x))}</p>}<p><b>{t(x > b.mid ? m.mehr : m.weniger)}</b></p><p className="rat">{t(m.tipp)}</p>
      <div className="zeile" style={{ flexWrap: 'wrap' }}>{goal ? <button className="btn" onClick={() => void setGoal(m.k, null)}><Flag size={14} />{t('Ziel aufheben')}</button> : <button className="btn" onClick={() => { const w = Math.max(Math.abs(b.mid) * 0.12, 0.5); void setGoal(m.k, { lo: b.v.length > 2 ? b.q1 : b.mid - w, hi: b.v.length > 2 ? b.q3 : b.mid + w, von: s.name }); toast(t('Ziel gesetzt. Beim Überarbeiten unter „Sätze“ siehst du bei jeder Szene, wie nah sie dran ist.')); }}><Flag size={14} />{t('Als Ziel setzen: {0} bis {1}', show(m, b.v.length > 2 ? b.q1 : b.mid - Math.max(Math.abs(b.mid) * 0.12, 0.5)), show(m, b.v.length > 2 ? b.q3 : b.mid + Math.max(Math.abs(b.mid) * 0.12, 0.5)))}</button>}
        {m.stellen && (src.length ? <button className="btn" disabled={load} onClick={find}><BookOpen size={14} />{load ? t('Suche Stellen …') : t('Zeig mir, wie andere es machen')}</button> : <button className="btn leicht" onClick={() => openBooks()}>{t('Für Beispiele aus anderen Büchern hol dir welche ins Regal')}</button>)}</div></div>
    {far.length > 1 && <div><h4>{up ? t('Am höchsten in diesen Kapiteln') : t('Am niedrigsten in diesen Kapiteln')}</h4><div className="kapitelbalken">{far.map(({ k, v }) => { const sc = me.szenen.find((y) => y.kap === k.id)?.id ?? k.id; return <button key={k.id} title={t('Zum Text')} onClick={() => openScene(sc)}><span className="kurz">{k.t ?? me.kapitel.find((y) => y.id === k.kap)?.t}</span><i><b style={{ width: `${Math.max(2, (v / max) * 100)}%` }} /></i><span className="zahl">{show(m, v)}</span></button>; })}</div></div>}
    {ex && <div className="beispiele">{ex.length ? ex.map((e, i) => { const y = shelf.find((q) => q.id === e.id) ?? s.books.find((q) => q.id === e.id); return <figure key={i}><blockquote>{e.text.filter((p: string) => p !== '***').map((p: string, k: number) => <p key={k}>{p}</p>)}</blockquote><figcaption>{y?.autor}: {y?.titel}{e.titel ? `, ${e.titel}` : ''} · {t(m.n)}: {show(m, e.wert)} <button className="btn leicht" onClick={() => set({ vergleichTab: 'lesen', vergleichBuch: `${e.id}:${e.nr}` })}>{t('Dort weiterlesen')}<ArrowRight size={13} /></button></figcaption></figure>; }) : <p className="leise">{t('Dazu wurde nichts gefunden.')}</p>}</div>}
  </div>;
}
/** Gesetzte Ziele und wie viele Kapitel sie schon treffen. */
function Aims({ me, jump }: { me: Mein; jump: (k: string) => void }) {
  const g = goals();
  return <section className="ziele"><h3>{t('Deine Ziele')}</h3>{Object.entries(g).filter(([k]) => metric(k)).map(([k, z]) => { const m = metric(k); const l = me.kapitel.filter((c) => c.z[k] !== undefined && c.w >= 200); const ok = l.filter((c) => inGoal(z, c.z[k])).length; return <button key={k} onClick={() => jump(k)}><Flag size={14} aria-hidden /><b>{t(m.n)}</b><span>{show(m, me.profil.z[k])}</span><span className="leise">{t('Ziel {0} bis {1}', show(m, z.lo), show(m, z.hi))}</span><span className="punkte" aria-hidden>{l.slice(0, 60).map((c) => <i key={c.id} className={inGoal(z, c.z[k]) ? 'ja' : ''} />)}</span><span className="leise klein">{t('{0} von {1} Kapiteln passen', ok, l.length)}</span></button>; })}</section>;
}
// ---------- Verlauf ----------
const CURVES: { k: 'stimmung' | 'rede' | 'satz' | 'tempo'; n: string; was: string }[] = [
  { k: 'rede', n: 'Dialog', was: 'Wo gesprochen wird und wo erzählt. Lange Strecken ohne Rede liest man langsamer.' },
  { k: 'satz', n: 'Länge der Sätze', was: 'Wörter je Satz. Kurze Sätze treiben an, lange bremsen.' },
  { k: 'stimmung', n: 'Helle und dunkle Wörter', was: 'Gezählt werden Wörter wie „lachen“ und „Tod“. Ironie versteht die Messung nicht: Nimm die Form ernst, nicht die einzelne Stelle.' },
  { k: 'tempo', n: 'Neues und Bekanntes', was: 'Oben kommen viele neue Wörter, also neue Orte, Dinge und Themen. Lange unten heißt: Die Geschichte bleibt beim selben.' },
];
function Course({ me, s }: { me: Mein; s: Satz }) {
  const p = me.profil;
  const [at, setAt] = useState<number | null>(null);
  const total = me.szenen.reduce((a, x) => a + x.w, 0);
  const place = (f: number) => { let w = f * total; for (const x of me.szenen) { w -= x.w; if (w <= 0) return x; } return me.szenen[me.szenen.length - 1]; };
  const here = at === null ? null : place((at + 0.5) / 40);
  return <div className="verlauf">
    <p className="leise" style={{ minHeight: 22 }} aria-live="off">{here ? <><b>{me.kapitel.find((k) => k.id === here.kap)?.t}</b> · {t('{0} % des Buchs, Klick öffnet die Szene', Math.round(((at! + 0.5) / 40) * 100))}</> : t('Von links nach rechts läuft dein ganzes Buch, vom ersten bis zum letzten Satz.')}</p>
    <div className="kurven">{CURVES.map((c) => p[c.k].length > 0 && <Curve4 key={c.k} c={c} me={p} books={s.books} solo={s.solo} at={at} setAt={setAt} open={(f) => { const x = place(f); if (x) openScene(x.id); }} />)}</div>
    <div className="legende klein leise" aria-hidden><span><i className="strich" />{t('dein Buch')}</span><span><i className="strich grau" />{s.solo ? s.books[0].titel : t('die Mitte')}</span>{!s.solo && <span><i className="zone" />{s.books.length < VIELE ? t('vom kleinsten bis zum größten Wert im Regal') : t('acht von zehn Büchern')}</span>}</div>
    <div className="kurven"><Lengths me={me} s={s} /><Sentences me={p} s={s} /></div>
  </div>;
}
function Curve4({ c, me, books, solo, at, setAt, open }: { c: (typeof CURVES)[number]; me: Profil; books: Buch[]; solo: boolean; at: number | null; setAt: (i: number | null) => void; open: (f: number) => void }) {
  const W = 560, H = 170, L = 46, B = 20;
  const v = me[c.k];
  const n = v.length;
  const all = useMemo(() => books.map((b) => b.profil[c.k]).filter((x) => x?.length === n), [books, c.k, n]);
  const col = (p: number) => Array.from({ length: n }, (_, i) => quant(all.map((x) => x[i]), p));
  const [lo, mid, hi] = useMemo(() => (all.length ? [col(all.length < VIELE ? 0 : 0.1), col(0.5), col(all.length < VIELE ? 1 : 0.9)] : [[], [], []]), [all]); // eslint-disable-line
  const vals = [...v, ...mid, ...(solo ? [] : [...lo, ...hi])];
  const a = Math.min(...vals, c.k === 'rede' || c.k === 'satz' ? 0 : Infinity);
  const z = Math.max(...vals);
  const X = (i: number) => L + ((i + 0.5) / n) * (W - L - 6);
  const Y = (x: number) => 8 + (1 - (x - a) / Math.max(z - a, 0.01)) * (H - B - 12);
  const path = (l: number[]) => l.map((x, i) => `${i ? 'L' : 'M'}${X(i).toFixed(1)} ${Y(x).toFixed(1)}`).join('');
  const f1 = (x: number) => (Math.abs(x) >= 10 ? String(Math.round(x)) : x.toFixed(1).replace('.', komma()));
  const idx = (e: React.MouseEvent<SVGSVGElement>) => { const r = e.currentTarget.getBoundingClientRect(); return Math.max(0, Math.min(n - 1, Math.floor((((e.clientX - r.left) / r.width) * W - L) / ((W - L - 6) / n)))); };
  return <figure className="kurve"><figcaption><b>{t(c.n)}</b><span className="klein leise">{t(c.was)}</span></figcaption>
    <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t('{0} im Verlauf, von {1} bis {2}', t(c.n), f1(Math.min(...v)), f1(Math.max(...v)))} onMouseMove={(e) => setAt(idx(e))} onMouseLeave={() => setAt(null)} onClick={(e) => open((idx(e) + 0.5) / n)}>
      {(c.k === 'stimmung' || c.k === 'tempo' ? [a, z] : [a, (a + z) / 2, z]).map((y, i) => <g key={i}><line x1={L} x2={W} y1={Y(y)} y2={Y(y)} stroke="var(--linie)" /><text x={L - 6} y={Y(y) + 4} textAnchor="end">{c.k === 'stimmung' ? t(i ? 'hell' : 'dunkel') : c.k === 'tempo' ? t(i ? 'neu' : 'gleich') : c.k === 'rede' ? `${Math.round(y)} %` : Math.round(y)}</text></g>)}
      {!solo && lo.length > 0 && <path d={`${path(lo)}${[...hi].map((x, i) => [x, i] as const).reverse().map(([x, i]) => `L${X(i).toFixed(1)} ${Y(x).toFixed(1)}`).join('')}Z`} fill="var(--leise)" opacity={0.14} />}
      {mid.length > 0 && <path d={path(mid)} fill="none" stroke="var(--leise)" strokeWidth={1.6} strokeDasharray="5 4" />}
      <path d={path(v)} fill="none" stroke="var(--tinte)" strokeWidth={2.4} strokeLinejoin="round" />
      {c.k === 'stimmung' && me.wenden.map((w, i) => { const k = Math.min(n - 1, Math.floor(w * n)); return <circle key={i} cx={X(k)} cy={Y(v[k])} r={4.5} fill="var(--blatt)" stroke="var(--tinte)" strokeWidth={2.2} />; })}
      {at !== null && <g pointerEvents="none"><line x1={X(at)} x2={X(at)} y1={6} y2={H - B} stroke="var(--leise)" strokeDasharray="2 3" /><circle cx={X(at)} cy={Y(v[at])} r={4} fill="var(--tinte)" /><text x={Math.min(W - 30, X(at) + 7)} y={Math.max(16, Y(v[at]) - 8)} style={{ fontWeight: 650, fill: 'var(--schrift)' }}>{c.k === 'stimmung' ? t(mid.length && v[at] < mid[at] - 0.4 ? 'dunkler' : mid.length && v[at] > mid[at] + 0.4 ? 'heller' : 'wie üblich') : c.k === 'tempo' ? '' : c.k === 'rede' ? `${Math.round(v[at])} %` : t('{0} Wörter', Math.round(v[at]))}</text></g>}
      <text x={L} y={H - 4}>{t('Anfang')}</text><text x={(W + L) / 2} y={H - 4} textAnchor="middle">{t('Mitte')}</text><text x={W - 4} y={H - 4} textAnchor="end">{t('Ende')}</text></svg></figure>;
}
function Lengths({ me, s }: { me: Mein; s: Satz }) {
  const l = me.kapitel;
  if (l.length < 2) return null;
  const mid = s.books.map((b) => b.profil.z.kapitel_laenge).filter((x) => x !== undefined);
  const m = mid.length ? quant(mid, 0.5) : 0;
  const max = Math.max(...l.map((k) => k.w), m) * 1.05;
  return <figure className="kurve"><figcaption><b>{t('Länge deiner Kapitel')}</b><span className="klein leise">{m ? t('Die Linie zeigt das mittlere Kapitel im Vergleich: {0} Wörter.', num(Math.round(m))) : t('Klick öffnet das Kapitel.')}</span></figcaption><div className="saeulen" data-max={t('{0} Wörter', num(Math.max(...l.map((k) => k.w))))} style={{ ['--linie-y' as any]: m ? `${(m / max) * 100}%` : '-10%' }}>{l.map((k) => <button key={k.id} title={`${k.t}: ${t('{0} Wörter', num(k.w))}`} aria-label={`${k.t}: ${t('{0} Wörter', num(k.w))}`} style={{ height: `${Math.max(2, (k.w / max) * 100)}%` }} onClick={() => openScene(me.szenen.find((y) => y.kap === k.id)?.id ?? k.id)} />)}</div></figure>;
}
function Sentences({ me, s }: { me: Profil; s: Satz }) {
  const o = me.saetze.map((_, i) => quant(s.books.map((b) => b.profil.saetze[i] ?? 0), 0.5));
  const max = Math.max(...me.saetze, ...o, 1);
  return <figure className="kurve"><figcaption><b>{t('Welche Satzlängen du benutzt')}</b><span className="klein leise">{t('Anteil der Sätze in Prozent. Der graue Strich zeigt den Vergleich.')}</span></figcaption><div className="saeulen verteilt">{me.saetze.map((v, i) => { const n = i === 10 ? '51+' : `${i * 5 + 1}–${i * 5 + 5}`; return <span key={i} title={t('{0} Wörter: du {1} %, Vergleich {2} %', n, v.toFixed(1).replace('.', komma()), o[i].toFixed(1).replace('.', komma()))}><i style={{ height: `${(v / max) * 100}%` }}>{v >= 1 && <em>{Math.round(v)} %</em>}</i><u style={{ bottom: `${(o[i] / max) * 100}%` }} /><small>{i % 2 ? '' : n}</small></span>; })}</div></figure>;
}
// ---------- Nebeneinander ----------
const LOOK: [string, string][] = [['dialog', 'Dialog'], ['satzlaenge', 'Satzlänge'], ['sinne', 'Sinneswörter'], ['adjektiv', 'Adjektive'], ['adverb', 'Adverbien'], ['verb', 'Verben'], ['', 'Ohne Farbe']];
type Seite = { t: string; b: string[] };
function Coloured({ p, look, lang }: { p: Seite | null; look: string; lang: string }) {
  const sheet = useSheet();
  const [r, setR] = useState<[number, number, number, number][]>([]);
  const [z, setZ] = useState<Record<string, number>>({});
  const b = useMemo(() => p?.b.slice(0, 400) ?? [], [p]);
  useEffect(() => { let off = false; setR([]); if (look && b.length) void api('vergleich.farben', { b, was: look, lang }).then((x) => !off && setR(x)).catch(fail); return () => { off = true; }; }, [b, look, lang]);
  useEffect(() => { let off = false; if (b.length) void api('vergleich.messen', { text: b.filter((x) => x !== '***').join('\n'), lang }).then((x) => !off && setZ(x.z)).catch(() => {}); return () => { off = true; }; }, [b, lang]);
  if (!p) return <p className="leise">{t('Lade den Text …')}</p>;
  const by = new Map<number, [number, number, number][]>();
  r.forEach(([i, a, e, l]) => by.set(i, [...(by.get(i) ?? []), [a, e, l]]));
  return <><div className="kurzwerte">{['laenge', 'satz', 'rede', 'sinne', 'adjektive'].map((k) => <span key={k}><b>{k === 'laenge' ? num(z.laenge ?? 0) : z[k] !== undefined ? show(metric(k), z[k]) : '–'}</b>{k === 'laenge' ? t('Wörter') : k === 'satz' ? t('Wörter je Satz') : k === 'rede' ? t('Dialog') : t('{0} je 1.000 Wörter', t(k === 'sinne' ? 'Sinneswörter' : 'Adjektive'))}</span>)}</div>
    <div className={`lesetext farbe-${look || 'keine'}`} tabIndex={0} {...sheet}>{b.map((x, i) => { if (x === '***') return <hr key={i} />; const s = by.get(i) ?? []; const o: React.ReactNode[] = []; let at = 0; s.forEach(([a, e, l], k) => { if (a > at) o.push(x.slice(at, a)); o.push(<mark key={k} data-l={l}>{x.slice(a, e)}</mark>); at = e; }); o.push(x.slice(at)); return <p key={i}>{o}</p>; })}</div></>;
}
function useChapter(id: string | undefined, nr: number): Seite | null {
  const [p, setP] = useState<Seite | null>(null);
  useEffect(() => { let off = false; setP(null); if (id) void api('buecher.kapitel', { id, nr }).then((x) => !off && setP(x)).catch(fail); return () => { off = true; }; }, [id, nr]);
  return p;
}
function useToc(id: string | undefined) {
  const [l, setL] = useState<{ t: string; w: number; aus: boolean; a: string }[]>([]);
  useEffect(() => { let off = false; setL([]); if (id) void api('buecher.inhalt', { id }).then((x) => !off && setL(x)).catch(fail); return () => { off = true; }; }, [id]);
  return l;
}
const name = (c: { t: string; a: string }, i: number) => c.t || t('Abschnitt {0}', i + 1);
/** Heißen mehrere Kapitel gleich („Erstes Kapitel“ in jedem Band), bekommt jedes seine Nummer im Buch. */
const names = (l: { t: string; a: string; aus: boolean }[]) => { const twice = new Set(l.map((c) => c.t)).size < l.length && l.some((c, i) => c.t && l.findIndex((x) => x.t === c.t) < i); let n = 0; return l.map((c, i) => { if (!c.aus) n++; return twice && !c.aus ? `${n}. ${name(c, i)}` : name(c, i); }); };
function Beside({ me, shelf, lang }: { me: Mein; shelf: Buch[]; lang: string }) {
  const [look, setLook] = useState('dialog');
  const [mine, setMine] = useState(me.kapitel[0]?.id ?? '');
  const [book, setBook] = useState(shelf[0]?.id ?? '');
  const [nr, setNr] = useState(0);
  const [left, setLeft] = useState<Seite | null>(null);
  const toc = useToc(book || undefined);
  useEffect(() => { const i = toc.findIndex((c) => !c.aus); if (i >= 0) setNr(i); }, [toc]);
  const right = useChapter(book && toc.length ? book : undefined, nr);
  useEffect(() => { let off = false; setLeft(null); if (mine) void api('vergleich.text', { id: mine }).then((x) => !off && setLeft(x)).catch(fail); return () => { off = true; }; }, [mine]);
  if (!shelf.length) return <NoBooks text={t('Hier liegt ein Kapitel von dir neben einem Kapitel aus einem anderen Buch, beide gleich eingefärbt. Dafür braucht es ein Buch im Regal.')} />;
  return <div className="neben"><div className="zeile" style={{ flexWrap: 'wrap' }}><span className="leise">{t('Einfärben')}</span><div className="chips" role="group" aria-label={t('Einfärben')}>{LOOK.map(([k, l]) => <button key={k} className="chip" aria-pressed={look === k} onClick={() => setLook(k)}>{t(l)}</button>)}</div><Key look={look} /></div>
    <div className="beide"><section aria-label={t('Dein Buch')}><Sel aria-label={t('Dein Kapitel')} v={mine} on={setMine} o={me.kapitel.map((k) => [k.id, k.t || t('Ohne Titel')])} /><Coloured p={left} look={look} lang={lang} /></section><section aria-label={t('Vergleichsbuch')}><div className="zeile"><Sel aria-label={t('Buch')} v={book} on={setBook} o={shelf.map((b) => [b.id!, `${b.autor}: ${b.titel}`])} /><Sel aria-label={t('Kapitel im anderen Buch')} v={String(nr)} on={(v) => setNr(+v)} o={names(toc).map((c, i) => [String(i), c] as [string, string]).filter((_, i) => !toc[i].aus)} /></div><Coloured p={right} look={look} lang={lang} /></section></div></div>;
}
const Key = ({ look }: { look: string }) => (look === 'satzlaenge' ? <span className="legende klein leise farbe-satzlaenge">{t('kurz')}{[0, 1, 2, 3, 4, 5].map((l) => <mark key={l} data-l={l}>&nbsp;&nbsp;</mark>)}{t('lang')}</span> : look === 'sinne' ? <span className="legende klein leise farbe-sinne">{['Sehen', 'Hören', 'Riechen', 'Schmecken', 'Fühlen'].map((l, i) => <mark key={l} data-l={i}>{t(l)}</mark>)}</span> : null);
const NoBooks = ({ text }: { text: string }) => <div className="leer-hinweis"><LibraryBig size={34} aria-hidden /><p>{text}</p><button className="btn haupt" onClick={() => openBooks()}>{t('Bücher holen')}</button></div>;
// ---------- Anfänge und Enden ----------
function Edges({ me, shelf }: { me: Mein; shelf: Buch[] }) {
  const sheet = useSheet();
  const [end, setEnd] = useState(false);
  const [kind, setKind] = useState(0);
  const [who, setWho] = useState<'alle' | 'mein' | 'regal'>(shelf.length ? 'regal' : 'mein');
  const [r, setR] = useState<Rand[]>([]);
  const [n, setN] = useState(30);
  useEffect(() => { let off = false; if (shelf.length) void api('buecher.raender', { ids: shelf.map((b) => b.id) }).then((x) => !off && setR(x)).catch(fail); return () => { off = true; }; }, [shelf]);
  useEffect(() => setN(30), [end, kind, who]);
  const K = (x: Rand) => (end ? x.ea : x.aa);
  const share = (l: Rand[], k: number) => (l.length ? Math.round((l.filter((x) => K(x) === k).length / l.length) * 100) : 0);
  const pool = who === 'mein' ? me.raender : who === 'regal' ? r : [...me.raender, ...r];
  // Reihum aus jedem Buch, sonst füllt eines die ersten Seiten
  const l = useMemo(() => { const c = new Map<string, number>(); return pool.filter((x) => !kind || K(x) === kind).map((x) => { const i = c.get(x.id) ?? 0; c.set(x.id, i + 1); return { x, i }; }).sort((a, b) => a.i - b.i).map((y) => y.x); }, [pool, kind, end]); // eslint-disable-line
  return <div className="raender"><p>{end ? t('Am Kapitelende entscheidet sich, ob jemand weiterliest. Sieh dir an, womit andere aufhören.') : t('Der erste Satz eines Kapitels sagt, wo wir sind und warum es uns angeht. Sieh dir an, wie andere anfangen.')}</p>
    <div className="zeile" style={{ flexWrap: 'wrap' }}><nav className="reiter" role="tablist"><button role="tab" aria-selected={!end} onClick={() => setEnd(false)}>{t('Anfänge')}</button><button role="tab" aria-selected={end} onClick={() => setEnd(true)}>{t('Enden')}</button></nav><Sel aria-label={t('Welche Bücher')} v={who} on={(v) => setWho(v as any)} o={[['regal', t('Aus dem Regal')], ['mein', t('Aus meinem Buch')], ['alle', t('Beides')]]} style={{ width: 'auto' }} /></div>
    {(me.raender.length > 0 || r.length > 0) && <table className="tabelle artentafel"><thead><tr><th>{end ? t('Hört auf mit') : t('Fängt an mit')}</th><th>{t('Dein Buch')}</th><th>{t('Dein Regal')}</th></tr></thead><tbody>{[1, 2, 3, 4, 5].map((k) => <tr key={k} data-an={kind === k || undefined}><td><button className="btn leicht" aria-pressed={kind === k} onClick={() => setKind(kind === k ? 0 : k)}>{t(EDGE[k])}</button></td>{[me.raender, r].map((x, i) => <td key={i}><i className={i ? 'grau' : ''} style={{ width: `${share(x, k) * 1.2}px` }} />{x.length ? `${share(x, k)} %` : '–'}</td>)}</tr>)}</tbody></table>}
    {!shelf.length && <NoBooks text={t('Mit Büchern im Regal siehst du hier hunderte Anfänge und Enden.')} />}
    <div className="randkarten">{l.slice(0, n).map((x, i) => { const b = shelf.find((y) => y.id === x.id); return <article key={i} className={b ? '' : 'mein'} {...sheet}><div>{(end ? x.e : x.a).map((p, k) => <p key={k}>{p}</p>)}</div><footer><span className="woher">{b ? `${b.autor}: ${b.titel}` : t('Dein Buch')}{x.t ? `, ${x.t}` : ''}</span><span className="art">{t(EDGE[K(x)])}</span><button className="btn leicht" onClick={() => (b ? set({ vergleichTab: 'lesen', vergleichBuch: `${x.id}:${x.nr}` }) : openScene(me.szenen.filter((y) => y.kap === x.kap).at(end ? -1 : 0)?.id ?? x.kap!))}>{t('Öffnen')}</button></footer></article>; })}</div>
    {n < l.length && <button className="btn" onClick={() => setN(n + 30)}>{t('Mehr zeigen')}</button>}</div>;
}
// ---------- Lesen wie ein Autor ----------
const ASK: [string, string][] = [['will', 'Was will die Hauptfigur in diesem Kapitel?'], ['kippt', 'An welcher Stelle ändert sich etwas?'], ['weiter', 'Warum liest man danach weiter?'], ['mit', 'Was davon probierst du in deinem Buch aus?']];
function Study({ shelf }: { shelf: Buch[] }) {
  const want = useStore((s) => s.vergleichBuch);
  const [book, setBook] = useState(want?.split(':')[0] ?? shelf[0]?.id ?? '');
  const [nr, setNr] = useState(want?.includes(':') ? +want.split(':')[1] : -1);
  const [look, setLook] = useState('dialog');
  useEffect(() => { if (want) { const [b, k] = want.split(':'); setBook(b); setNr(k ? +k : -1); set({ vergleichBuch: undefined }); } }, [want]);
  const b = shelf.find((x) => x.id === book) ?? shelf[0];
  const toc = useToc(b?.id);
  const i = nr >= 0 && nr < toc.length ? nr : toc.findIndex((c) => !c.aus);
  const p = useChapter(toc.length ? b?.id : undefined, Math.max(0, i));
  const notes = useStore((s) => s.settings.vergleich?.notizen) ?? {};
  const mine = notes[`${b?.id}:${i}`] ?? {};
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => { box.current?.scrollTo(0, 0); }, [p]);
  if (!b) return <NoBooks text={t('Nimm ein gutes Buch auseinander: Wo wird geredet, wo erzählt, wo kippt es, womit endet jedes Kapitel? Dafür braucht es ein Buch im Regal.')} />;
  const save = (k: string, v: string) => void put('settings', 'vergleich', { notizen: { ...notes, [`${b.id}:${i}`]: { ...mine, [k]: v } } });
  const nm = names(toc);
  const real = toc.map((c, k) => ({ c, k })).filter((x) => !x.c.aus);
  const max = Math.max(...real.map((x) => x.c.w), 1);
  const at = real.findIndex((x) => x.k === i);
  return <div className="studie"><aside aria-label={t('Kapitel')}><Sel aria-label={t('Buch')} v={b.id!} on={(v) => { setBook(v); setNr(-1); }} o={shelf.map((x) => [x.id!, `${x.autor}: ${x.titel}`])} /><div className="kapitelliste">{real.map(({ c, k }) => <button key={k} aria-current={k === i} onClick={() => setNr(k)}><span className="kurz">{nm[k]}</span>{notes[`${b.id}:${k}`] && <NotebookPen size={13} aria-label={t('Mit Notiz')} />}<i style={{ width: `${(c.w / max) * 46}px` }} title={t('{0} Wörter', num(c.w))} /></button>)}</div></aside>
    <div className="lesespalte" ref={box}><div className="zeile" style={{ flexWrap: 'wrap' }}><h3 className="fuell">{nm[i] ?? ''}</h3><Sel aria-label={t('Einfärben')} v={look} on={setLook} o={LOOK.map(([k, l]) => [k, t(l)])} style={{ width: 'auto' }} /><Key look={look} /></div><Xray p={p} /><Coloured p={p} look={look} lang={b.sprache} /><div className="zeile" style={{ justifyContent: 'space-between', marginTop: 20 }}><button className="btn" disabled={at <= 0} onClick={() => setNr(real[at - 1].k)}>{t('Voriges Kapitel')}</button><button className="btn" disabled={at >= real.length - 1} onClick={() => setNr(real[at + 1].k)}>{t('Nächstes Kapitel')}</button></div></div>
    <aside className="fragen" aria-label={t('Lies mit dem Stift')}><h3>{t('Lies mit dem Stift')}</h3>{ASK.map(([k, q]) => <F key={k + i + b.id} l={t(q)}><textarea rows={3} defaultValue={mine[k] ?? ''} onBlur={(e) => e.target.value !== (mine[k] ?? '') && save(k, e.target.value)} /></F>)}<button className="btn" disabled={!ASK.some(([k]) => mine[k])} onClick={() => void keep(t('Gelernt aus {0}, {1}', b.titel, nm[i]), ASK.filter(([k]) => mine[k]).flatMap(([k, q]) => [t(q), mine[k]]))}><NotebookPen size={15} />{t('In die Recherche legen')}</button><p className="klein leise">{t('Deine Notizen gehören zu diesem Projekt. Der Text des Buchs bleibt nur auf diesem Rechner.')}</p></aside></div>;
}
/** Röntgenbild eines Kapitels: ein Strich je Absatz, gefärbt nach Rede, mit Schnitten. */
function Xray({ p }: { p: Seite | null }) {
  const l = useMemo(() => (p?.b ?? []).map((x) => { if (x === '***') return null; const w = x.split(/\s+/).length; const d = (x.match(/[„»“"][^“«”"]*[“«”"]/g) ?? []).join(' ').split(/\s+/).filter(Boolean).length; return { w, d: Math.min(1, d / w) }; }), [p]);
  if (l.length < 4) return null;
  return <div className="roentgen" role="img" aria-label={t('Aufbau des Kapitels: {0} Absätze, {1} Schnitte', l.filter(Boolean).length, l.filter((x) => !x).length)}><div>{l.map((x, i) => (x ? <i key={i} style={{ flexGrow: Math.max(6, x.w), ['--d' as any]: `${Math.round(x.d * 100)}%` }} title={`${t('{0} Wörter', x.w)}, ${t('{0} % Dialog', Math.round(x.d * 100))}`} onClick={(e) => e.currentTarget.closest('.lesespalte')?.querySelectorAll('.lesetext > *')[i]?.scrollIntoView({ block: 'center', behavior: 'smooth' })} /> : <b key={i} />))}</div><small className="leise">{t('Jeder Balken ist ein Absatz, der farbige Teil ist Dialog. Klick springt hin.')}</small></div>;
}
// ---------- Üben ----------
type Test = { k: string; lo?: number; hi?: number; l: string };
type Uebung = { id: string; n: string; ziel: string; tun: string; stelle?: [string, boolean]; test: Test[]; vergleich?: boolean };
const DRILLS: Uebung[] = [
  { id: 'rhythmus', n: 'Den Takt nachbauen', ziel: 'Du bekommst ein Gefühl dafür, wie lange und kurze Sätze zusammenspielen.', tun: 'Schreib rund 100 Wörter über etwas ganz anderes, aber mit denselben Satzlängen wie im Vorbild. Die Balken zeigen, wie nah du dran bist.', stelle: ['rhythmus', true], test: [{ k: 'laenge', lo: 80, l: 'Mindestens 80 Wörter' }], vergleich: true },
  { id: 'dialog', n: 'Nur mit Stimmen', ziel: 'Du lernst, eine Lage allein durch Rede zu zeigen.', tun: 'Zwei Menschen wollen dasselbe, aber nur einer kann es bekommen. Schreib die Szene fast nur als Dialog, ohne auffällige Redewörter.', stelle: ['rede', true], test: [{ k: 'laenge', lo: 120, l: 'Mindestens 120 Wörter' }, { k: 'rede', lo: 65, l: 'Mindestens zwei Drittel Dialog' }, { k: 'sagte', lo: 80, l: 'Höchstens eine auffällige Redebegleitung von fünf' }] },
  { id: 'sinne', n: 'Mit geschlossenen Augen', ziel: 'Orte werden echt, wenn man sie hört, riecht und spürt.', tun: 'Beschreib einen Ort aus deinem Buch, an dem deine Figur nichts sehen kann. Nutz Hören, Riechen und Fühlen.', stelle: ['sinne', true], test: [{ k: 'laenge', lo: 100, l: 'Mindestens 100 Wörter' }, { k: 'hoeren', lo: 15, l: 'Man hört etwas' }, { k: 'riechen', lo: 5, l: 'Man riecht etwas' }, { k: 'fuehlen', lo: 15, l: 'Man spürt etwas' }] },
  { id: 'kurz', n: 'Atemlos', ziel: 'Du übst Tempo für Szenen, in denen es eng wird.', tun: 'Deine Figur wird verfolgt. Schreib die letzten Sekunden mit kurzen Sätzen und starken Verben.', stelle: ['satz_kurz', true], test: [{ k: 'laenge', lo: 80, l: 'Mindestens 80 Wörter' }, { k: 'satz', hi: 8, l: 'Im Schnitt höchstens 8 Wörter je Satz' }, { k: 'adjektive', hi: 60, l: 'Wenige Adjektive' }] },
  { id: 'lang', n: 'Der lange Atem', ziel: 'Lange Sätze, die tragen, statt zu ermüden.', tun: 'Beschreib einen Abend in wenigen, sehr langen Sätzen. Lies laut: Jeder Satz muss in einem Zug verständlich sein.', stelle: ['satz_lang', true], test: [{ k: 'laenge', lo: 90, l: 'Mindestens 90 Wörter' }, { k: 'satz', lo: 28, l: 'Im Schnitt mindestens 28 Wörter je Satz' }] },
  { id: 'filter', n: 'Direkt hinein', ziel: 'Leser erleben selbst, statt der Figur beim Erleben zuzusehen.', tun: 'Schreib eine Schrecksekunde ohne „sie sah“, „er hörte“, „ich spürte“. Lass die Dinge einfach geschehen.', test: [{ k: 'laenge', lo: 80, l: 'Mindestens 80 Wörter' }, { k: 'filter', hi: 0, l: 'Kein Filterwort' }, { k: 'passiv', hi: 0, l: 'Kein Passiv' }] },
  { id: 'nackt', n: 'Ohne Schmuck', ziel: 'Du merkst, wie viel Hauptwörter und Verben allein schaffen.', tun: 'Beschreib einen Menschen, den du kennst, ohne ein einziges Adjektiv. Zeig ihn durch das, was er tut.', stelle: ['adjektive', false], test: [{ k: 'laenge', lo: 80, l: 'Mindestens 80 Wörter' }, { k: 'adjektive', hi: 12, l: 'Fast keine Adjektive' }, { k: 'verben', lo: 130, l: 'Viele Verben' }] },
  { id: 'anfang', n: 'Drei Anfänge', ziel: 'Der erste Einfall ist selten der beste.', tun: 'Schreib den Anfang deines Kapitels dreimal neu: einmal mit Rede, einmal mit einem Bild, einmal mit einer Frage. Trenn sie mit einer Leerzeile.', test: [{ k: 'laenge', lo: 90, l: 'Mindestens 90 Wörter' }, { k: 'frage', lo: 5, l: 'Eine Frage kommt vor' }, { k: 'rede', lo: 8, l: 'Rede kommt vor' }] },
];
function Practice({ shelf, lang, me }: { shelf: Buch[]; lang: string; me: Mein }) {
  const sheet = useSheet();
  const [id, setId] = useState(DRILLS[0].id);
  const d = DRILLS.find((x) => x.id === id)!;
  const done = useStore((s) => s.settings.vergleich?.geuebt) ?? {};
  const [src, setSrc] = useState<any[] | null>(null);
  const [i, setI] = useState(0);
  const [text, setText] = useState('');
  const [r, setR] = useState<Profil | null>(null);
  const [lens, setLens] = useState<[number[], number[]]>([[], []]);
  useEffect(() => { let off = false; setSrc(null); setI(0); setText(''); if (d.stelle && shelf.length) void api('buecher.stellen', { ids: shelf.map((b) => b.id), was: d.stelle[0], hoch: d.stelle[1], n: 6 }).then((x) => !off && setSrc(x)).catch(fail); return () => { off = true; }; }, [id, shelf]); // eslint-disable-line
  useEffect(() => { let off = false; const h = setTimeout(() => { if (text.trim()) void api('vergleich.messen', { text, lang }).then((x) => !off && setR(x)).catch(() => {}); else setR(null); }, 350); return () => { off = true; clearTimeout(h); }; }, [text, lang]);
  const own = useMemo(() => (shelf.length ? undefined : vorbild(id, lang)), [shelf.length, id, lang]);
  const from = src?.[i] ?? (own && { text: own });
  const count = async (b: string[]) => { const x: [number, number, number, number][] = await api('vergleich.farben', { b, was: 'satzlaenge', lang }); return x.map(([k, a, e]) => b[k].slice(a, e).split(/\s+/).filter((w) => /[\p{L}\d]/u.test(w)).length); };
  useEffect(() => { if (!d.vergleich) return; let off = false; void Promise.all([count(from?.text?.filter((x: string) => x !== '***') ?? []), count(text.split('\n').filter((x) => x.trim()))]).then((x) => !off && setLens(x)).catch(() => {}); return () => { off = true; }; }, [from, text]); // eslint-disable-line
  const ok = d.test.map((x) => { const v = r?.z[x.k]; return v !== undefined && !(x.k !== 'laenge' && (r?.z.laenge ?? 0) < 25) && (x.lo === undefined || v >= x.lo) && (x.hi === undefined || v <= x.hi); });
  const all = ok.every(Boolean);
  const b = shelf.find((y) => y.id === from?.id);
  void me;
  return <div className="ueben"><nav aria-label={t('Übungen')}>{DRILLS.map((x) => <button key={x.id} aria-current={x.id === id} onClick={() => setId(x.id)}><b>{t(x.n)}</b>{done[x.id] ? <span className="klein leise">{t('{0}-mal geschafft', done[x.id])}</span> : null}</button>)}</nav>
    <div className="blattpaar"><header><h3>{t(d.n)}</h3><p className="leise">{t(d.ziel)}</p><p><b>{t('Aufgabe:')}</b> {t(d.tun)}</p></header>
      <div className={d.stelle ? 'beide' : ''}>{d.stelle && <section><h4>{t('Vorbild')}</h4>{from ? <><blockquote className="vorbild" tabIndex={0} {...sheet}>{from.text.filter((x: string) => x !== '***').map((x: string, k: number) => <p key={k}>{x}</p>)}</blockquote><div className="zeile klein leise"><span className="fuell">{own ? <>{t('Beispiel aus dem Programm. Mit Büchern im Regal stehen hier echte Stellen.')} <button className="btn leicht" onClick={() => openBooks()}>{t('Bücher holen')}</button></> : `${b?.autor}: ${b?.titel}`}</span>{(src?.length ?? 0) > 1 && <button className="btn leicht" onClick={() => setI((i + 1) % src!.length)}>{t('Andere Stelle')}</button>}</div></> : shelf.length ? <p className="leise">{src ? t('Dazu wurde nichts gefunden.') : t('Suche Stellen …')}</p> : <p className="leise">{t('Mit Büchern im Regal steht hier eine passende Stelle als Vorbild.')} <button className="btn leicht" onClick={() => openBooks()}>{t('Bücher holen')}</button></p>}</section>}
        <section><h4>{t('Dein Text')}</h4><textarea className="uebungstext" {...sheet} value={text} rows={12} aria-label={t('Dein Text')} placeholder={t('Fang einfach an. Hier geht nichts kaputt.')} onChange={(e) => setText(e.target.value)} />
          <ul className="haken-liste">{d.test.map((x, k) => <li key={k} className={ok[k] ? '' : 'nein'}><i aria-hidden>{ok[k] ? '✓' : '○'}</i><span>{t(x.l)}{r && x.k !== 'laenge' && r.z[x.k] !== undefined ? ` (${t('jetzt {0}', show(metric(x.k) ?? ({ e: '' } as M), r.z[x.k]))})` : r && x.k === 'laenge' ? ` (${t('jetzt {0}', num(r.z.laenge ?? 0))})` : ''}</span></li>)}</ul>
          <div className="zeile" style={{ flexWrap: 'wrap' }}><button className="btn haupt" disabled={!all} onClick={() => { void (async () => { await put('settings', 'vergleich', { geuebt: { ...done, [d.id]: (done[d.id] ?? 0) + 1 } }); await keep(t('Übung: {0}', t(d.n)), text.split('\n')); setText(''); })(); }}>{t('Geschafft, aufheben')}</button><button className="btn" disabled={!text.trim()} onClick={() => void keep(t('Übung: {0}', t(d.n)), text.split('\n'))}>{t('Nur aufheben')}</button></div></section></div>
      {d.vergleich && lens[0].length > 0 && <div className="takt" role="img" aria-label={t('Satzlängen im Vergleich')}><div><small>{t('Vorbild')}</small>{lens[0].slice(0, 40).map((x, k) => <i key={k} style={{ height: 4 + Math.min(60, x * 1.6) }} title={t('{0} Wörter', x)} />)}</div><div className="ich"><small>{t('Du')}</small>{lens[1].slice(0, 40).map((x, k) => <i key={k} style={{ height: 4 + Math.min(60, x * 1.6) }} title={t('{0} Wörter', x)} />)}</div><p className="klein leise">{t('Jeder Balken ist ein Satz. Je höher, desto mehr Wörter.')}</p></div>}
    </div></div>;
}
/** Kleiner Kasten beim Durchgang „Sätze“: Wie nah ist diese Szene an den gesetzten Zielen? */
export function SceneGoals({ id }: { id: string }) {
  const g = useStore((s) => s.settings.vergleich?.ziele) as Record<string, { lo: number; hi: number }> | undefined;
  const saving = useStore((s) => s.saving);
  const [z, setZ] = useState<Record<string, number>>({});
  const any = !!g && Object.keys(g).length > 0;
  useEffect(() => { if (!any || saving) return; let off = false; void api('vergleich.mein').then((x: Mein) => !off && setZ(x.szenen.find((y) => y.id === id)?.z ?? {})).catch(() => {}); return () => { off = true; }; }, [id, any, saving]);
  if (!any) return null;
  return <div className="szenenziele"><b>{t('Deine Ziele')}</b>{Object.entries(g!).filter(([k]) => metric(k)).map(([k, v]) => { const m = metric(k); const x = z[k]; const ok = inGoal({ ...v, von: '' }, x); return <span key={k} className={ok ? 'ja' : ''}><i aria-hidden>{ok ? '✓' : x === undefined ? '·' : x > v.hi ? '↓' : '↑'}</i>{t(m.n)}<span className="leise">{show(m, x)} ({show(m, v.lo)}–{show(m, v.hi)})</span></span>; })}</div>;
}
